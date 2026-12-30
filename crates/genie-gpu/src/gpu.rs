//! D3D and WinRT objects are created, used and released on the renderer thread.
//! The frame-arrived callback only wakes that thread.
use super::PxRect;
use std::mem::size_of;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use windows::{
    core::{factory, s, Error, Interface, Result, PCSTR},
    Foundation::TypedEventHandler,
    Graphics::{
        Capture::*,
        DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
    },
    Win32::{
        Foundation::{E_FAIL, HMODULE, HWND, S_OK},
        Graphics::{
            Direct3D::{Fxc::*, *},
            Direct3D11::*,
            DirectComposition::*,
            Dxgi::{Common::*, *},
        },
        System::WinRT::{Direct3D11::*, Graphics::Capture::IGraphicsCaptureItemInterop},
    },
};

pub(super) fn fail(why: &str) -> Error {
    Error::new(E_FAIL, why)
}

fn required<T>(value: Option<T>) -> Result<T> {
    value.ok_or_else(|| fail("D3D11 returned a null object"))
}

const SHADER: &str = include_str!("genie.hlsl");
const FORMAT: DXGI_FORMAT = DXGI_FORMAT_B8G8R8A8_UNORM;
const SAMPLES: DXGI_SAMPLE_DESC = DXGI_SAMPLE_DESC { Count: 1, Quality: 0 };

fn compile(entry: PCSTR, profile: PCSTR) -> Result<Vec<u8>> {
    let mut code = None;
    let mut errors = None;
    unsafe {
        let result = D3DCompile(
            SHADER.as_ptr().cast(),
            SHADER.len(),
            s!("genie.hlsl"),
            None,
            None,
            entry,
            profile,
            D3DCOMPILE_ENABLE_STRICTNESS | D3DCOMPILE_OPTIMIZATION_LEVEL3,
            0,
            &mut code,
            Some(&mut errors),
        );
        if let Err(e) = result {
            if let Some(blob) = errors {
                let bytes = std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize());
                return Err(Error::new(e.code(), String::from_utf8_lossy(bytes).trim_end_matches('\0')));
            }
            return Err(e);
        }
        let blob = required(code)?;
        Ok(std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize()).to_vec())
    }
}

fn hardware(factory: &IDXGIFactory2) -> Result<(ID3D11Device, ID3D11DeviceContext, String)> {
    unsafe {
        let mut last = fail("No local hardware D3D11 adapter with feature level 11.0");
        for index in 0.. {
            let adapter = match factory.EnumAdapters1(index) {
                Ok(a) => a,
                Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
                Err(e) => return Err(e),
            };
            let d = adapter.GetDesc1()?;
            if d.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 | DXGI_ADAPTER_FLAG_REMOTE.0) as u32 != 0 {
                continue;
            }
            // D3D_DRIVER_TYPE_UNKNOWN is required with an explicit non-null hardware adapter.
            let (mut dev, mut ctx) = (None, None);
            let attempt = D3D11CreateDevice(
                &adapter,
                D3D_DRIVER_TYPE_UNKNOWN,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut dev),
                None,
                Some(&mut ctx),
            );
            if let Err(e) = attempt {
                last = e;
                continue;
            }
            let name = String::from_utf16_lossy(&d.Description);
            let label = format!("{} (vendor {:04x}, device {:04x}, flags {:#x})", name.trim_end_matches('\0'), d.VendorId, d.DeviceId, d.Flags);
            return Ok((required(dev)?, required(ctx)?, label));
        }
        Err(last)
    }
}

pub(super) struct Gpu {
    factory: IDXGIFactory2,
    dev: ID3D11Device,
    ctx: ID3D11DeviceContext,
    winrt: IDirect3DDevice,
    composition: IDCompositionDevice,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    sampler: ID3D11SamplerState,
    uniforms: ID3D11Buffer,
    pub label: String,
}

pub(super) struct Surface {
    _target: IDCompositionTarget,
    _visual: IDCompositionVisual,
    swap: IDXGISwapChain1,
    rtv: ID3D11RenderTargetView,
    canvas: PxRect,
    sideways: bool,
    icon: PxRect,
}

#[derive(Clone)]
pub(super) struct Image {
    srv: ID3D11ShaderResourceView,
    pub rect: PxRect,
    pub bytes: u64,
    pub at: Instant,
}

impl Gpu {
    pub fn new() -> Result<Self> {
        unsafe {
            let factory: IDXGIFactory2 = CreateDXGIFactory1()?;
            let (dev, ctx, label) = hardware(&factory)?;
            // Windows.Graphics.Capture may also use this device internally.
            let protection: ID3D11Multithread = ctx.cast()?;
            let _ = protection.SetMultithreadProtected(true);
            let dxgi: IDXGIDevice = dev.cast()?;
            let winrt = CreateDirect3D11DeviceFromDXGIDevice(&dxgi)?.cast()?;
            let composition = DCompositionCreateDevice(&dxgi)?;
            let mut vs = None;
            let mut ps = None;
            dev.CreateVertexShader(&compile(s!("vs_main"), s!("vs_5_0"))?, None, Some(&mut vs))?;
            dev.CreatePixelShader(&compile(s!("ps_main"), s!("ps_5_0"))?, None, Some(&mut ps))?;
            let mut sampler = None;
            dev.CreateSamplerState(
                &D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                    AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                    ComparisonFunc: D3D11_COMPARISON_NEVER,
                    MaxAnisotropy: 1,
                    MaxLOD: f32::MAX,
                    ..Default::default()
                },
                Some(&mut sampler),
            )?;
            let mut uniforms = None;
            dev.CreateBuffer(
                &D3D11_BUFFER_DESC { ByteWidth: size_of::<[[f32; 4]; 4]>() as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() },
                None,
                Some(&mut uniforms),
            )?;
            eprintln!("Genie hardware · {label}");
            Ok(Self { factory, dev, ctx, winrt, composition, vs: required(vs)?, ps: required(ps)?, sampler: required(sampler)?, uniforms: required(uniforms)?, label })
        }
    }

    pub fn check(&self) -> Result<()> {
        unsafe { self.dev.GetDeviceRemovedReason() }
    }

    pub fn surface(&self, hwnd: HWND, canvas: PxRect, src: PxRect, icon: PxRect) -> Result<Surface> {
        unsafe {
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: canvas.w as u32,
                Height: canvas.h as u32,
                Format: FORMAT,
                SampleDesc: SAMPLES,
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                ..Default::default()
            };
            let swap = self.factory.CreateSwapChainForComposition(&self.dev, &desc, None)?;
            let buf: ID3D11Texture2D = swap.GetBuffer(0)?;
            let mut rtv = None;
            self.dev.CreateRenderTargetView(&buf, None, Some(&mut rtv))?;
            let target = self.composition.CreateTargetForHwnd(hwnd, true)?;
            let visual = self.composition.CreateVisual()?;
            visual.SetContent(&swap)?;
            target.SetRoot(&visual)?;
            self.composition.Commit()?;
            Ok(Surface { _target: target, _visual: visual, swap, rtv: required(rtv)?, canvas, sideways: src.sideways(icon), icon })
        }
    }

    pub fn wait_commit(&self) -> Result<()> {
        unsafe { self.composition.WaitForCommitCompletion() }
    }

    // Diagnostic path only. This query reads counters, never texture pixels.
    pub fn query(&self) -> Result<ID3D11Query> {
        let mut out = None;
        unsafe {
            self.dev.CreateQuery(&D3D11_QUERY_DESC { Query: D3D11_QUERY_PIPELINE_STATISTICS, MiscFlags: 0 }, Some(&mut out))?;
        }
        required(out)
    }

    pub fn counters(&self, query: &ID3D11Query) -> Result<Option<(u64, u64)>> {
        let mut stats = D3D11_QUERY_DATA_PIPELINE_STATISTICS::default();
        // The projected GetData signature folds S_FALSE into Ok(()). Keep the raw
        // HRESULT here so an incomplete query never counts as evidence of execution.
        unsafe {
            let status = (Interface::vtable(&self.ctx).GetData)(
                Interface::as_raw(&self.ctx),
                Interface::as_raw(query),
                (&mut stats as *mut D3D11_QUERY_DATA_PIPELINE_STATISTICS).cast(),
                size_of::<D3D11_QUERY_DATA_PIPELINE_STATISTICS>() as u32,
                D3D11_ASYNC_GETDATA_DONOTFLUSH.0 as u32,
            );
            status.ok()?;
            Ok((status == S_OK).then_some((stats.VSInvocations, stats.PSInvocations)))
        }
    }

    pub fn draw(&self, surface: &Surface, image: &Image, t: f32, opacity: f32, query: Option<&ID3D11Query>) -> Result<()> {
        let c = surface.canvas;
        let side = surface.sideways;
        let constants = [image.rect.local(c, side), surface.icon.local(c, side), [c.w as f32, c.h as f32, t, opacity], [u8::from(side) as f32, 0., 0., 0.]];
        let ctx = &self.ctx;
        unsafe {
            ctx.UpdateSubresource(&self.uniforms, 0, None, constants.as_ptr().cast(), 0, 0);
            ctx.OMSetRenderTargets(Some(&[Some(surface.rtv.clone())]), None);
            ctx.ClearRenderTargetView(&surface.rtv, &[0.; 4]);
            ctx.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: c.w as f32, Height: c.h as f32, MaxDepth: 1., ..Default::default() }]));
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            ctx.VSSetShader(&self.vs, None);
            ctx.PSSetShader(&self.ps, None);
            let buffers = [Some(self.uniforms.clone())];
            ctx.VSSetConstantBuffers(0, Some(&buffers));
            ctx.PSSetConstantBuffers(0, Some(&buffers));
            ctx.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            ctx.PSSetShaderResources(0, Some(&[Some(image.srv.clone())]));
            if let Some(q) = query {
                ctx.Begin(q);
            }
            ctx.Draw(4, 0);
            if let Some(q) = query {
                ctx.End(q);
            }
            ctx.PSSetShaderResources(0, Some(&[None]));
            ctx.OMSetRenderTargets(None, None);
            let result = surface.swap.Present(1, DXGI_PRESENT(0));
            result.ok()?;
            if result != S_OK {
                return Err(fail(&format!("Present status {result:?}")));
            }
        }
        Ok(())
    }

    fn copy_frame(&self, frame: &Direct3D11CaptureFrame, rect: PxRect) -> Result<Image> {
        let sz = frame.ContentSize()?;
        if (sz.Width, sz.Height) != (rect.w, rect.h) {
            return Err(fail("Window size changed during capture"));
        }
        unsafe {
            let access: IDirect3DDxgiInterfaceAccess = frame.Surface()?.cast()?;
            let src: ID3D11Texture2D = access.GetInterface()?;
            let mut actual = D3D11_TEXTURE2D_DESC::default();
            src.GetDesc(&mut actual);
            if actual.Format != FORMAT || actual.Width < sz.Width as u32 || actual.Height < sz.Height as u32 || actual.SampleDesc.Count != 1 {
                return Err(fail("Unexpected WGC texture format or size"));
            }
            let desc = D3D11_TEXTURE2D_DESC {
                Width: sz.Width as u32,
                Height: sz.Height as u32,
                MipLevels: 0,
                ArraySize: 1,
                Format: FORMAT,
                SampleDesc: SAMPLES,
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
                MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32,
                ..Default::default()
            };
            let mut texture = None;
            self.dev.CreateTexture2D(&desc, None, Some(&mut texture))?;
            let texture = required(texture)?;
            let mut view = None;
            self.dev.CreateShaderResourceView(&texture, None, Some(&mut view))?;
            let srv = required(view)?;
            let area = D3D11_BOX { right: desc.Width, bottom: desc.Height, back: 1, ..Default::default() };
            self.ctx.CopySubresourceRegion(&texture, 0, 0, 0, 0, &src, 0, Some(&area));
            self.ctx.GenerateMips(&srv);
            // Submit the copy before returning the frame to WGC, even when merely caching.
            self.ctx.Flush();
            self.check()?;
            let (mut w, mut h) = (desc.Width as u64, desc.Height as u64);
            let mut bytes = 0;
            loop {
                bytes += w * h * 4;
                if w == 1 && h == 1 {
                    break;
                }
                w = (w / 2).max(1);
                h = (h / 2).max(1);
            }
            Ok(Image { srv, rect, bytes, at: Instant::now() })
        }
    }
}

pub(super) struct Capture {
    session: GraphicsCaptureSession,
    pool: Direct3D11CaptureFramePool,
    token: i64,
    rx: Receiver<()>,
    started: Instant,
    pub rect: PxRect,
}

impl Capture {
    pub fn start(gpu: &Gpu, hwnd: HWND, bounds: &[PxRect]) -> Result<Self> {
        if !GraphicsCaptureSession::IsSupported()? {
            return Err(fail("Windows Graphics Capture unavailable"));
        }
        let interop: IGraphicsCaptureItemInterop = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        let item: GraphicsCaptureItem = unsafe { interop.CreateForWindow(hwnd)? };
        let sz = item.Size()?;
        let rect = bounds.iter().copied().find(|r| (r.w, r.h) == (sz.Width, sz.Height)).ok_or_else(|| fail("WGC dimensions do not match physical window bounds"))?;
        if !rect.valid(1) || i64::from(rect.w) * i64::from(rect.h) > 40_000_000 {
            return Err(fail("Invalid capture dimensions"));
        }
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&gpu.winrt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, sz)?;
        let session = pool.CreateCaptureSession(&item)?;
        let (tx, rx) = mpsc::sync_channel(1);
        let token = pool.FrameArrived(&TypedEventHandler::new(move |_, _| {
            let _ = tx.try_send(());
            Ok(())
        }))?;
        let capture = Self { session, pool, token, rx, started: Instant::now(), rect };
        // Older Windows builds do not expose this optional cursor control.
        let _ = capture.session.SetIsCursorCaptureEnabled(false);
        capture.session.StartCapture()?;
        Ok(capture)
    }

    pub fn poll(&self, gpu: &Gpu) -> Result<Option<Image>> {
        if self.rx.try_recv().is_ok() {
            let frame = self.pool.TryGetNextFrame()?;
            let result = gpu.copy_frame(&frame, self.rect);
            frame.Close()?;
            return result.map(Some);
        }
        if self.started.elapsed() > Duration::from_millis(180) {
            return Err(fail("WGC first frame timed out"));
        }
        Ok(None)
    }
}
impl Drop for Capture {
    fn drop(&mut self) {
        let _ = self.pool.RemoveFrameArrived(self.token);
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

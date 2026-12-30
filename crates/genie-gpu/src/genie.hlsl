// All coordinates except texture UVs and the final clip-space position are physical pixels.
// The CPU swaps rectangle axes for a side dock. Sampling swaps them back.
cbuffer Animation : register(b0) {
    float4 src;             // left, top, right, bottom (local, in warp axes)
    float4 dst;
    float4 frame;           // canvas width, height, t (0 = window), opacity
    float4 options;         // transpose axes, reserved
};
Texture2D<float4> windowImage : register(t0);
SamplerState imageSampler : register(s0);

struct Varying {
    float4 pos : SV_Position;
    nointerpolation float3 vertical : TEXCOORD0; // top, bottom, toward top
};

float bend(float lead, float t) {
    float p = saturate(t*1.65 - (1.0-lead)*0.65);
    return 0.5 - 0.5*cos(3.141592653589793*p);
}

Varying vs_main(uint id : SV_VertexID) {
    float t = frame.z;
    float u = 1.0-saturate(t/0.62);
    float nearT = 1.0-u*u*u;
    float farT = t*t*t;
    bool up = dst.y+dst.w < src.y+src.w;
    float2 ys = lerp(src.yw,dst.yw,up ? float2(nearT,farT) : float2(farT,nearT));
    // Bend is monotone across rows, so its two endpoints enclose every row.
    float2 a = lerp(src.xz,dst.xz,bend(0.0,t));
    float2 b = lerp(src.xz,dst.xz,bend(1.0,t));
    float2 lo = float2(min(a.x,b.x),ys.x)-1.0;
    float2 hi = float2(max(a.y,b.y),ys.y)+1.0;
    float2 q = float2(id & 1u, id >> 1u);
    float2 xy = lerp(lo,hi,options.x > 0.5 ? q.yx : q);
    if (options.x > 0.5) xy = xy.yx;
    Varying result;
    result.pos = float4(xy/frame.xy*float2(2.0,-2.0)+float2(-1.0,1.0),0.0,1.0);
    result.vertical = float3(ys, up ? 1.0 : 0.0);
    return result;
}

float4 ps_main(Varying input) : SV_Target {
    float2 p = options.x > 0.5 ? input.pos.yx : input.pos.xy;
    float2 ys = input.vertical.xy;
    float v = (p.y-ys.x)/max(ys.y-ys.x,0.001);
    float lead = input.vertical.z > 0.5 ? 1.0-v : v;
    float2 xs = lerp(src.xz,dst.xz,bend(saturate(lead),frame.z));
    float u = (p.x-xs.x)/max(xs.y-xs.x,0.001);
    float2 uv = options.x > 0.5 ? float2(v,u) : float2(u,v);
    // Inverse mapping samples once per pixel. Derivatives must precede the divergent branch.
    float2 gx = ddx(uv), gy = ddy(uv);
    float2 side = float2(p.x-xs.x,xs.y-p.x);
    float2 ax = saturate(0.5+side/max(fwidth(side),1.0));
    float ay = saturate(0.5+min(p.y-ys.x,ys.y-p.y));
    float opacity = ax.x*ax.y*ay*frame.w;
    if (opacity <= 0.0) return 0.0;
    // WGC BGRA is premultiplied. Attenuate all channels together, including alpha.
    return windowImage.SampleGrad(imageSampler,uv,gx,gy)*opacity;
}

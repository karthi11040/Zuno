//! Ctrl+Alt+Shift and a letter, for whatever one would otherwise click. Three keys, so that no
//! program and no keyboard layout loses one of its own.
use crate::state::*;
use std::rc::Rc;
use zuno_core::config::{Config, Island};
use zuno_core::i18n::tr;

/// Letter, what it does in words, and the action for that.
pub fn all(cfg: &Config) -> Vec<(char, &'static str, Act)> {
    let open = |w: What| Act::Toggle(w);
    let widget = |i: Island| Act::Toggle(What::Widget(i));
    let set = |f: fn(&mut Config)| Act::Set(Rc::new(f));
    vec![
        ('H', tr("Home panel"), open(What::Home)),
        ('S', tr("Start and search"), open(What::Start)),
        ('Q', tr("Quick settings"), open(What::Quick(Quick::Main))),
        ('V', tr("Clipboard"), open(What::Clips)),
        ('O', tr("Settings"), Act::Open(What::Settings(Page::General))),
        ('F', tr("Weather"), open(What::Weather)),
        ('M', tr("Memory"), widget(Island::Memory)),
        ('P', tr("Processor"), widget(Island::Cpu)),
        ('D', tr("Disks"), widget(Island::Disk)),
        ('N', tr("Network"), widget(Island::Network)),
        ('A', tr("AI limits"), widget(Island::Ai)),
        ('G', "GitHub", widget(Island::Github)),
        ('C', tr("Currency"), widget(Island::Currency)),
        ('E', tr("Notes"), widget(Island::Notes)),
        ('U', tr("Screen time"), widget(Island::ScreenTime)),
        ('W', tr("Wallpaper"), widget(Island::Wallpaper)),
        ('I', tr("Notch"), set(|c| c.general.notch_enabled ^= true)),
        ('K', tr("Desktop groups"), set(|c| c.general.desktop_groups ^= true)),
        ('J', tr("New group"), Act::Open(What::Settings(Page::Groups))),
        ('X', tr("Do not disturb"), set(|c| c.alerts.do_not_disturb ^= true)),
        (
            'R',
            if cfg.bar.hide == zuno_core::config::Hide::Always { tr("Show the bar") } else { tr("Hide the bar") },
            set(|c| {
                use zuno_core::config::Hide;
                c.bar.hide = if c.bar.hide == Hide::Always { Hide::Never } else { Hide::Always };
            }),
        ),
        ('L', tr("Colour picker"), Act::ColorPicker),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_letter_is_taken_twice() {
        let mut v: Vec<_> = all(&Config::default()).iter().map(|k| k.0).collect();
        let n = v.len();
        v.sort_unstable();
        v.dedup();
        assert_eq!(v.len(), n);
    }
}

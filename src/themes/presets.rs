use crate::config::schema::{
    BarConfig, ColorConfig, KeyWidth, LayoutConfig, LogoConfig, ModuleEntry, SectionConfig,
    ThemeBundle,
};

pub fn builtin_themes() -> Vec<ThemeBundle> {
    vec![
        ThemeBundle {
            name: "windows-accent".into(),
            description: "Dynamic Windows DWM accent color with rounded cards and Windows 11 logo"
                .into(),
            colors: ColorConfig::default(),
            logo: LogoConfig::default(),
            layout: LayoutConfig::default(),
            bar: BarConfig::default(),
            icon_pack: None,
            sections: None,
            embedded_logo_art: None,
        },
        ThemeBundle {
            name: "catppuccin-mocha".into(),
            description: "Pastel mauve, sapphire and teal palette with rounded cards".into(),
            colors: ColorConfig {
                primary: "#CBA6F7".into(),
                secondary: "#89B4FA".into(),
                accent: "#CBA6F7".into(),
                label: "#89DCEB".into(),
                value: "#CDD6F4".into(),
                border: "#585B70".into(),
                muted: "#9399B2".into(),
                gradient: vec!["#CBA6F7".into(), "#89B4FA".into(), "#94E2D5".into()],
                ok: "#A6E3A1".into(),
                warn: "#F9E2AF".into(),
                crit: "#F38BA8".into(),
                ..ColorConfig::default()
            },
            logo: LogoConfig {
                source: "builtin:win11".into(),
                position: "left".into(),
                color_mode: "gradient".into(),
                gradient: vec!["#CBA6F7".into(), "#89B4FA".into(), "#94E2D5".into()],
                ..LogoConfig::default()
            },
            layout: LayoutConfig {
                style: "cards".into(),
                border: "rounded".into(),
                separator: " │ ".into(),
                color_palette_style: "dots".into(),
                ..LayoutConfig::default()
            },
            bar: BarConfig {
                width: 12,
                style: "smooth".into(),
                ..BarConfig::default()
            },
            icon_pack: None,
            sections: None,
            embedded_logo_art: None,
        },
        ThemeBundle {
            name: "tokyo-night".into(),
            description: "Deep indigo, cyan and magenta neon accents with sharp borders".into(),
            colors: ColorConfig {
                primary: "#7AA2F7".into(),
                secondary: "#BB9AF7".into(),
                accent: "#7DCFFF".into(),
                label: "#7AA2F7".into(),
                value: "#C0CAF5".into(),
                border: "#414868".into(),
                muted: "#565F89".into(),
                gradient: vec!["#7AA2F7".into(), "#BB9AF7".into(), "#7DCFFF".into()],
                ok: "#9ECE6A".into(),
                warn: "#E0AF68".into(),
                crit: "#F7768E".into(),
                ..ColorConfig::default()
            },
            logo: LogoConfig {
                source: "builtin:win11".into(),
                position: "left".into(),
                color_mode: "gradient".into(),
                gradient: vec!["#7AA2F7".into(), "#BB9AF7".into()],
                ..LogoConfig::default()
            },
            layout: LayoutConfig {
                style: "cards".into(),
                border: "sharp".into(),
                separator: " › ".into(),
                color_palette_style: "diamonds".into(),
                ..LayoutConfig::default()
            },
            bar: BarConfig {
                width: 12,
                style: "thin".into(),
                ..BarConfig::default()
            },
            icon_pack: None,
            sections: None,
            embedded_logo_art: None,
        },
        ThemeBundle {
            name: "gruvbox".into(),
            description: "Warm retro amber, orange and aqua palette with double borders".into(),
            colors: ColorConfig {
                primary: "#FE8019".into(),
                secondary: "#FABD2F".into(),
                accent: "#FABD2F".into(),
                label: "#8EC07C".into(),
                value: "#EBDBB2".into(),
                border: "#665C54".into(),
                muted: "#928374".into(),
                gradient: vec!["#FE8019".into(), "#FABD2F".into(), "#B8BB26".into()],
                ok: "#B8BB26".into(),
                warn: "#FABD2F".into(),
                crit: "#FB4934".into(),
                ..ColorConfig::default()
            },
            logo: LogoConfig {
                source: "builtin:win10".into(),
                position: "left".into(),
                color_mode: "gradient".into(),
                gradient: vec!["#FE8019".into(), "#FABD2F".into()],
                ..LogoConfig::default()
            },
            layout: LayoutConfig {
                style: "cards".into(),
                border: "double".into(),
                separator: " : ".into(),
                color_palette_style: "blocks".into(),
                ..LayoutConfig::default()
            },
            bar: BarConfig {
                width: 12,
                style: "blocks".into(),
                ..BarConfig::default()
            },
            icon_pack: None,
            sections: None,
            embedded_logo_art: None,
        },
        ThemeBundle {
            name: "dracula".into(),
            description: "High-contrast violet, pink and mint palette".into(),
            colors: ColorConfig {
                primary: "#BD93F9".into(),
                secondary: "#FF79C6".into(),
                accent: "#FF79C6".into(),
                label: "#8BE9FD".into(),
                value: "#F8F8F2".into(),
                border: "#6272A4".into(),
                muted: "#6272A4".into(),
                gradient: vec!["#BD93F9".into(), "#FF79C6".into(), "#8BE9FD".into()],
                ok: "#50FA7B".into(),
                warn: "#F1FA8C".into(),
                crit: "#FF5555".into(),
                ..ColorConfig::default()
            },
            logo: LogoConfig {
                source: "builtin:win11".into(),
                position: "left".into(),
                color_mode: "gradient".into(),
                gradient: vec!["#BD93F9".into(), "#FF79C6".into()],
                ..LogoConfig::default()
            },
            layout: LayoutConfig {
                style: "cards".into(),
                border: "rounded".into(),
                separator: " │ ".into(),
                color_palette_style: "pills".into(),
                ..LayoutConfig::default()
            },
            bar: BarConfig {
                width: 12,
                style: "dots".into(),
                ..BarConfig::default()
            },
            icon_pack: None,
            sections: None,
            embedded_logo_art: None,
        },
        ThemeBundle {
            name: "nord".into(),
            description: "Polar blues and frost accents with clean classic layout".into(),
            colors: ColorConfig {
                primary: "#88C0D0".into(),
                secondary: "#81A1C1".into(),
                accent: "#88C0D0".into(),
                label: "#81A1C1".into(),
                value: "#ECEFF4".into(),
                border: "#4C566A".into(),
                muted: "#616E88".into(),
                gradient: vec!["#8FBCBB".into(), "#88C0D0".into(), "#5E81AC".into()],
                ok: "#A3BE8C".into(),
                warn: "#EBCB8B".into(),
                crit: "#BF616A".into(),
                ..ColorConfig::default()
            },
            logo: LogoConfig {
                source: "builtin:windows-minimal".into(),
                position: "left".into(),
                color_mode: "gradient".into(),
                gradient: vec!["#8FBCBB".into(), "#81A1C1".into()],
                ..LogoConfig::default()
            },
            layout: LayoutConfig {
                style: "classic".into(),
                border: "none".into(),
                separator: "  ".into(),
                color_palette_style: "bars".into(),
                ..LayoutConfig::default()
            },
            bar: BarConfig {
                width: 12,
                style: "thin".into(),
                ..BarConfig::default()
            },
            icon_pack: None,
            sections: None,
            embedded_logo_art: None,
        },
        ThemeBundle {
            name: "cyberpunk".into(),
            description: "Electric magenta, yellow and cyan gradient with thick borders".into(),
            colors: ColorConfig {
                primary: "#FF2A85".into(),
                secondary: "#00F0FF".into(),
                accent: "#FCEE09".into(),
                label: "#00F0FF".into(),
                value: "#F8FAFC".into(),
                border: "#FF2A85".into(),
                muted: "#94A3B8".into(),
                gradient: vec!["#FF2A85".into(), "#FCEE09".into(), "#00F0FF".into()],
                ok: "#00FF9F".into(),
                warn: "#FCEE09".into(),
                crit: "#FF003C".into(),
                ..ColorConfig::default()
            },
            logo: LogoConfig {
                source: "builtin:terminal".into(),
                position: "left".into(),
                color_mode: "gradient".into(),
                gradient: vec!["#FF2A85".into(), "#FCEE09".into(), "#00F0FF".into()],
                ..LogoConfig::default()
            },
            layout: LayoutConfig {
                style: "cards".into(),
                border: "thick".into(),
                separator: " // ".into(),
                color_palette_style: "blocks".into(),
                ..LayoutConfig::default()
            },
            bar: BarConfig {
                width: 14,
                style: "blocks".into(),
                ..BarConfig::default()
            },
            icon_pack: None,
            sections: None,
            embedded_logo_art: None,
        },
        ThemeBundle {
            name: "minimal".into(),
            description: "Borderless compact layout with small logo and crisp typography".into(),
            colors: ColorConfig {
                primary: "#E5E7EB".into(),
                secondary: "#9CA3AF".into(),
                accent: "#A87855".into(),
                header: "accent".into(),
                label: "#A87855".into(),
                value: "#F3F4F6".into(),
                border: "#374151".into(),
                muted: "#6B7280".into(),
                gradient: vec!["#A87855".into(), "#E5E7EB".into()],
                ok: "#34D399".into(),
                warn: "#FBBF24".into(),
                crit: "#F87171".into(),
            },
            logo: LogoConfig {
                source: "builtin:win11-small".into(),
                position: "left".into(),
                color_mode: "theme".into(),
                padding_right: 3,
                ..LogoConfig::default()
            },
            layout: LayoutConfig {
                style: "minimal".into(),
                border: "none".into(),
                separator: "  ".into(),
                key_width: KeyWidth::Auto("auto".into()),
                header_underline: false,
                color_palette_style: "none".into(),
                ..LayoutConfig::default()
            },
            bar: BarConfig {
                width: 10,
                style: "thin".into(),
                ..BarConfig::default()
            },
            icon_pack: Some("none".into()),
            sections: None,
            embedded_logo_art: None,
        },
        ThemeBundle {
            name: "retro-95".into(),
            description: "Classic Windows 95 logo with ASCII borders and teal-silver palette"
                .into(),
            colors: ColorConfig {
                primary: "#008080".into(),
                secondary: "#C0C0C0".into(),
                accent: "#00B4B4".into(),
                header: "accent".into(),
                label: "#00D4D4".into(),
                value: "#E5E7EB".into(),
                border: "#808080".into(),
                muted: "#A0A0A0".into(),
                gradient: vec!["#008080".into(), "#C0C0C0".into()],
                ok: "#00C853".into(),
                warn: "#FFD600".into(),
                crit: "#FF1744".into(),
            },
            logo: LogoConfig {
                source: "builtin:win95".into(),
                position: "left".into(),
                color_mode: "theme".into(),
                ..LogoConfig::default()
            },
            layout: LayoutConfig {
                style: "cards".into(),
                border: "ascii".into(),
                separator: " : ".into(),
                color_palette_style: "blocks".into(),
                ..LayoutConfig::default()
            },
            bar: BarConfig {
                width: 12,
                style: "ascii".into(),
                ..BarConfig::default()
            },
            icon_pack: Some("ascii".into()),
            sections: None,
            embedded_logo_art: None,
        },
        ThemeBundle {
            name: "full-dashboard".into(),
            description:
                "Multi-section Windows dashboard showcasing sensors, media, WSL, network and Git"
                    .into(),
            colors: ColorConfig {
                primary: "windows".into(),
                secondary: "#38BDF8".into(),
                accent: "windows".into(),
                label: "#38BDF8".into(),
                value: "#F1F5F9".into(),
                border: "#334155".into(),
                muted: "#94A3B8".into(),
                gradient: vec!["#38BDF8".into(), "#818CF8".into(), "#C084FC".into()],
                ok: "#34D399".into(),
                warn: "#FBBF24".into(),
                crit: "#F87171".into(),
                ..ColorConfig::default()
            },
            logo: LogoConfig {
                source: "builtin:rust-win".into(),
                position: "left".into(),
                color_mode: "gradient".into(),
                gradient: vec!["#38BDF8".into(), "#818CF8".into()],
                ..LogoConfig::default()
            },
            layout: LayoutConfig {
                style: "cards".into(),
                border: "rounded".into(),
                separator: " │ ".into(),
                color_palette_style: "dots".into(),
                ..LayoutConfig::default()
            },
            bar: BarConfig {
                width: 12,
                style: "smooth".into(),
                ..BarConfig::default()
            },
            icon_pack: None,
            sections: Some(vec![
                SectionConfig {
                    title: Some("System".into()),
                    border: None,
                    modules: vec![
                        ModuleEntry::Name("os".into()),
                        ModuleEntry::Name("host".into()),
                        ModuleEntry::Name("kernel".into()),
                        ModuleEntry::Name("uptime".into()),
                        ModuleEntry::Name("shell".into()),
                        ModuleEntry::Name("terminal".into()),
                        ModuleEntry::Name("packages".into()),
                    ],
                },
                SectionConfig {
                    title: Some("Hardware & Sensors".into()),
                    border: None,
                    modules: vec![
                        ModuleEntry::Name("cpu".into()),
                        ModuleEntry::Name("gpu".into()),
                        ModuleEntry::Name("gpu_temp".into()),
                        ModuleEntry::Name("memory".into()),
                        ModuleEntry::Name("swap".into()),
                        ModuleEntry::Name("disk".into()),
                        ModuleEntry::Name("display".into()),
                        ModuleEntry::Name("power_plan".into()),
                        ModuleEntry::Name("bios".into()),
                        ModuleEntry::Name("battery".into()),
                    ],
                },
                SectionConfig {
                    title: Some("Environment & Dev".into()),
                    border: None,
                    modules: vec![
                        ModuleEntry::Name("win_theme".into()),
                        ModuleEntry::Name("media".into()),
                        ModuleEntry::Name("keyboard".into()),
                        ModuleEntry::Name("local_ip".into()),
                        ModuleEntry::Name("wifi".into()),
                        ModuleEntry::Name("vpn".into()),
                        ModuleEntry::Name("wsl".into()),
                        ModuleEntry::Name("docker".into()),
                        ModuleEntry::Name("git".into()),
                        ModuleEntry::Name("colors".into()),
                    ],
                },
            ]),
            embedded_logo_art: None,
        },
    ]
}

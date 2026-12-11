use native_ui::{Button, ColorScheme, Interaction, Theme};

#[test]
fn light_and_dark_actions_meet_wcag_aa_contrast() {
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let theme = Theme::for_scheme(scheme);
        let regular = theme.button(Button::Primary, Interaction::default());
        let pressed = theme.button(
            Button::Primary,
            Interaction {
                pressed: true,
                ..Default::default()
            },
        );
        let disabled = theme.button(
            Button::Primary,
            Interaction {
                disabled: true,
                pressed: true,
                ..Default::default()
            },
        );
        assert!(
            regular.fill.contrast(regular.text) >= 4.5,
            "{scheme:?} primary contrast too low"
        );
        assert!(
            pressed.fill.contrast(pressed.text) >= 4.5,
            "{scheme:?} pressed contrast too low"
        );
        assert_ne!(pressed.fill, regular.fill);
        assert_eq!(disabled.fill, theme.colors.disabled);
        assert!(theme.colors.paper.contrast(theme.colors.ink) >= 7.0);
    }
}

#[test]
fn focus_row_and_input_states_work_in_both_themes() {
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let theme = Theme::for_scheme(scheme);
        let selected = theme.button(
            Button::Quiet,
            Interaction {
                selected: true,
                ..Default::default()
            },
        );
        let focused = theme.button(
            Button::Quiet,
            Interaction {
                selected: true,
                keyboard_focus: true,
                ..Default::default()
            },
        );
        assert!(selected.focus.is_none());
        assert_eq!(selected.fill, focused.fill);
        assert!(focused.focus.unwrap().contrast(focused.fill) >= 3.0);

        let row = theme.row(Interaction {
            hovered: true,
            ..Default::default()
        });
        assert_eq!(row.fill, theme.colors.hover);

        let input = theme.input(Interaction {
            keyboard_focus: true,
            ..Default::default()
        });
        assert_eq!(input.border, Some(theme.colors.focus));

        assert_eq!(theme.uses_motion(false), theme.motion.control_ms);
        assert_eq!(theme.uses_motion(true), 0);
        assert_eq!(theme.uses_popup_motion(true), 0);
    }

    assert_eq!(Theme::BACKDROP.default, "mica_alt");
}

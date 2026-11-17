use super::input::{Back, Input};

pub(super) fn finished(outcome: &std::io::Result<Option<Back>>, requested: Option<Operation>) -> Option<Operation> {
    match (outcome, requested) {
        (Ok(Some(Back::Empty)), Some(_)) => Some(Operation::Nothing),
        (Ok(_), requested) => requested,
        (Err(error), Some(_)) if crate::is_nothing(error) => Some(Operation::Nothing),
        _ => None,
    }
}

pub(super) fn shortcut(key: &gpui::Keystroke) -> Option<&'static str> {
    let modifiers = &key.modifiers;
    let secondary = if cfg!(target_os = "macos") {
        modifiers.platform && !modifiers.control
    } else { modifiers.control && !modifiers.platform };
    if !secondary || modifiers.alt || (modifiers.shift && key.key != "z") {
        return None;
    }
    match key.key.as_str() {
        "z" if modifiers.shift => Some("edit.redo"),
        "z" => Some("edit.undo"),
        "y" => Some("edit.redo"),
        "a" => Some("edit.select_all"),
        "b" => Some("format.bold"),
        "i" => Some("format.italic"),
        "u" => Some("format.underline"),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Applied,
    Processed,
    Copied,
    Cut,
    Pasted,
    Nothing,
}

#[derive(Clone, Debug)]
pub struct OperationFinished(pub Operation);

impl Input {
    pub(super) fn completion(&self) -> Option<Operation> {
        match self {
            Input::Run { commands, notify: true, .. } if !commands.is_empty() => {
                if commands.iter().any(|(id, _)| crate::commands::find(id).is_ok_and(|c| c.check == crate::commands::Check::Finished)) {
                    Some(Operation::Processed)
                } else { Some(Operation::Applied) }
            }
            Input::Copy { cut: false } => Some(Operation::Copied),
            Input::Copy { cut: true } => Some(Operation::Cut),
            Input::Paste | Input::PasteOnly(_) => Some(Operation::Pasted),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_explicit_commands_produce_completion_notices() {
        assert_eq!(Input::Run { commands: vec![], at: None, notify: true }.completion(), None);
        assert_eq!(Input::Run { commands: vec![("format.bold", vec![])], at: None, notify: true }.completion(), Some(Operation::Applied));
        assert_eq!(Input::Run { commands: vec![("find.run", vec![])], at: None, notify: false }.completion(), None);
        assert_eq!(Input::Run { commands: vec![("find.replace", vec![])], at: None, notify: true }.completion(), Some(Operation::Processed));
        assert_eq!(Input::Text { commit: true, text: "中文".into() }.completion(), None);
        assert_eq!(Input::Key { char_code: 0, key_code: 1026 }.completion(), None);
        assert_eq!(Input::Key { char_code: 0, key_code: 513 | 0x2000 }.completion(), None);
        assert_eq!(Input::Key { char_code: 0, key_code: 513 | 0x6000 }.completion(), None);
        assert_eq!(Input::Copy { cut: false }.completion(), Some(Operation::Copied));
        assert_eq!(Input::Paste.completion(), Some(Operation::Pasted));
        assert_eq!(Input::Theme("light").completion(), None);
    }

    #[test]
    fn known_editing_shortcuts_use_checked_commands_and_unknown_keys_do_not() {
        let modifier = if cfg!(target_os = "macos") { "cmd" } else { "ctrl" };
        for (key, id) in [("z", "edit.undo"), ("shift-z", "edit.redo"), ("b", "format.bold"), ("a", "edit.select_all")] {
            let key = gpui::Keystroke::parse(&format!("{modifier}-{key}")).unwrap();
            assert_eq!(shortcut(&key), Some(id));
            assert!(crate::commands::find(id).unwrap().args_json(&[]).is_ok());
        }
        for key in ["a", "ctrl-alt-b", "ctrl-shift-a", "ctrl-j"] {
            assert!(shortcut(&gpui::Keystroke::parse(key).unwrap()).is_none());
        }
    }

    #[test]
    fn clipboard_success_is_independent_of_html_markers_and_errors_never_succeed() {
        assert_eq!(finished(&Ok(Some(Back::Copied(None))), Some(Operation::Copied)), Some(Operation::Copied));
        assert_eq!(finished(&Ok(Some(Back::Copied(None))), Some(Operation::Cut)), Some(Operation::Cut));
        assert_eq!(finished(&Ok(Some(Back::Empty)), Some(Operation::Copied)), Some(Operation::Nothing));
        assert_eq!(finished(&Ok(Some(Back::Empty)), Some(Operation::Pasted)), Some(Operation::Nothing));
        assert_eq!(finished(&Ok(None), Some(Operation::Pasted)), Some(Operation::Pasted));
        assert_eq!(finished(&Err(std::io::Error::other("write refused")), Some(Operation::Cut)), None);
        assert_eq!(finished(&Ok(None), None), None);
    }

    #[test]
    fn empty_history_shortcut_reports_nothing_and_formatting_waits_for_the_worker() {
        let cx = gpui::TestAppContext::single();
        let _quit = ely_ui::testing::quit_on_drop(&cx);
        let install = crate::install_dir().expect("built engine required");
        let (view, _worker) = cx.update(|app| crate::view::tests::live_view(app, &install));
        let notices = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        cx.update(|app| {
            let seen = notices.clone();
            app.subscribe(&view, move |_, event: &OperationFinished, _| seen.borrow_mut().push(event.0)).detach();
        });
        let modifier = if cfg!(target_os = "macos") { "cmd" } else { "ctrl" };
        for (index, (key, expected)) in [("z", Operation::Nothing), ("b", Operation::Applied)].into_iter().enumerate() {
            cx.update(|app| view.update(app, |view, _| {
                assert!(view.key_down(&gpui::Keystroke::parse(&format!("{modifier}-{key}")).unwrap()));
            }));
            assert_eq!(notices.borrow().len(), index);
            let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while notices.borrow().len() <= index && std::time::Instant::now() < until {
                if !cx.executor().tick() { cx.executor().advance_clock(std::time::Duration::from_millis(20)); }
            }
            assert_eq!(notices.borrow().get(index), Some(&expected));
        }
    }
}

use super::{Input, LokView};

impl LokView {
    pub fn prepare_selection_scope(&mut self) {
        if self.search_input != 0 {
            self.send(Input::ResetSearchSelection);
        }
    }

    /// A Find All highlight can be a selection spanning the document.
    pub fn can_replace_selection(&self) -> bool {
        self.settled()
            && !self.pointer_held()
            && self.search_input == 0
            && self.graphic().is_none()
            && !self.selection().is_empty()
    }

    pub(super) fn note_search_selection(&mut self, input: &Input) {
        if let Input::Run { commands, .. } = input
            && commands.iter().any(|(id, _)| matches!(*id, "find.run" | "find.replace"))
        {
            self.search_input = self.sent;
        }
    }
}

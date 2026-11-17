use super::*;

impl LokView {
    /// Marks an awaited utility edit pending.
    pub fn begin_utility_edit(&mut self, cx: &mut Context<Self>) -> io::Result<()> {
        if !self.settled() {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "document input is pending",
            ));
        }
        self.utility_pending = true;
        cx.notify();
        Ok(())
    }

    /// Counts completion, including a possible partial failure.
    pub fn finish_utility_edit(&mut self, now: Option<&Doc>, cx: &mut Context<Self>) {
        assert!(self.utility_pending, "an awaited utility edit");
        self.utility_pending = false;
        self.edited += 1;
        let revision = now
            .filter(|now| self.doc.same_document(now))
            .map(|now| now.rev);
        if let Some(revision) = revision {
            self.seen_revision(revision);
        }
        cx.emit(Reported);
        cx.notify();
    }

    /// Queues a command for the current selection.
    pub fn run(&mut self, id: &str, values: &[&str]) -> io::Result<()> {
        self.run_with_notice(id, values, true)
    }

    /// Internal recounts retain errors without success toasts.
    pub fn run_quiet(&mut self, id: &str, values: &[&str]) -> io::Result<()> {
        self.run_with_notice(id, values, false)
    }

    fn run_with_notice(&mut self, id: &str, values: &[&str], notify: bool) -> io::Result<()> {
        let command = crate::commands::find(id)?;
        if command.addressed(values) {
            return Err(io::Error::other(format!(
                "{id} names something by number; run it at the state it was read"
            )));
        }
        self.send(input::Input::Run {
            commands: vec![command.owned(values)?],
            at: None,
            notify,
        });
        Ok(())
    }

    /// Queues a command for the original read.
    pub fn run_at(&mut self, at: &Doc, id: &str, values: &[&str]) -> io::Result<()> {
        self.run_all_at(at, &[(id, values)])
    }

    /// Validates the source and queues one checked batch.
    pub fn run_all_at(&mut self, at: &Doc, commands: &[(&str, &[&str])]) -> io::Result<()> {
        if !self.doc.same_document(at) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the read belongs to another document",
            ));
        }
        let commands = commands
            .iter()
            .map(|(id, values)| crate::commands::find(id)?.owned(values))
            .collect::<io::Result<_>>()?;
        self.send(input::Input::Run {
            commands,
            at: Some(at.clone()),
            notify: true,
        });
        Ok(())
    }
}

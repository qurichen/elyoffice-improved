//! Tool rows: find and replace, spelling, compare.

use super::{Arg, Check, Command, command};

/// Find one (0) or all (1), with the options.
const FIND: [Arg; 6] = [
    Arg::Loose("SearchItem.SearchString"),
    Arg::Bool("SearchItem.Backward"),
    Arg::Int("SearchItem.Command", "unsigned short", 0, 1),
    Arg::Int("SearchItem.TransliterateFlags", "long", 0, 256),
    Arg::Int("SearchItem.SearchFlags", "long", 0, 16),
    Arg::Int("SearchItem.AlgorithmType2", "short", 1, 2),
];

/// Writer encodes the selection scope with both REG_NOT_*LINE bits.
const fn replace_args(scoped: bool) -> [Arg; 7] {
    let first_command = if scoped { 3 } else { 2 };
    let flags = if scoped { 0x1800 } else { 0 };
    [
        Arg::Loose("SearchItem.SearchString"),
        Arg::Bool("SearchItem.Backward"),
        Arg::Int("SearchItem.Command", "unsigned short", first_command, 3),
        Arg::Int("SearchItem.TransliterateFlags", "long", 0, 256),
        Arg::Int("SearchItem.SearchFlags", "long", flags, flags | 16),
        Arg::Int("SearchItem.AlgorithmType2", "short", 1, 2),
        Arg::Loose("SearchItem.ReplaceString"),
    ]
}

/// Find, replace, spelling and compare commands.
pub(super) const ROWS: &[Command] = &[
    Command { target: super::Target::Document, ..command("spell.online", ".uno:SpellOnline",
        &[Arg::Bool("Enable")], Check::Reports) },
    command("edit.text", ".uno:InsertText", &[Arg::Loose("Text")], Check::Result),
    command("edit.paragraph", ".uno:InsertPara", &[], Check::Result),
    Command { target: super::Target::Document, ..command("doc.metadata", ".uno:ElySetMetadata",
        &[Arg::Text("Name"), Arg::Loose("Value")], Check::Result) },
    command("find.run", ".uno:ExecuteSearch", &FIND, Check::Finished),
    command(
        "find.replace",
        ".uno:ExecuteSearch",
        &replace_args(false),
        Check::Finished,
    ),
    command(
        "find.replace_selection",
        ".uno:ExecuteSearch",
        &replace_args(true),
        Check::Result,
    ),
    command(
        "spell.apply",
        ".uno:SpellCheckApplySuggestion",
        &[Arg::Text("ApplyRule")],
        Check::Undoable,
    ),
    command(
        "spell.ignore_all",
        ".uno:SpellCheckIgnoreAll",
        &[Arg::Text("Type")],
        Check::Finished,
    ),
    command(
        "view.theme",
        ".uno:ChangeTheme",
        &[Arg::Text("NewTheme")],
        Check::Finished,
    ),
    command(
        "doc.compare",
        ".uno:CompareDocuments",
        &[Arg::Text("URL"), Arg::Bool("NoAcceptDialog")],
        Check::Result,
    ),
];

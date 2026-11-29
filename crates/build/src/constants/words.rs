/// Every sentence the CLI prints (docs/00: words live in constants; code never spells a sentence inline).
pub const PROGRAM: &str = "psxrs-build";

pub const USAGE: &str = "usage: psxrs-build <verb> [arguments]

verbs:
  info <source>     print console, id, title, version of a package or folder (P1)
  show <source>     open the window with a source's title and icon (P1)
  contract          print the launcher contract (written at X10)
";

pub const VERB_NOT_IN_THIS_BUILD: &str =
    "is not in this build yet; it arrives with the P1 slice (docs/01-PLAN.md)";
pub const UNKNOWN_VERB: &str = "unknown verb";

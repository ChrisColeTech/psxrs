/// Every sentence the CLI prints (docs/00: words live in constants; code never spells a sentence inline).
pub const PROGRAM: &str = "psxrs-build";

pub const USAGE: &str = "usage: psxrs-build <verb> [arguments]

verbs:
  info <source>     print console, id, title, version of a package or folder
  list <source>     print every inner file of a package
  show <source>     open the developer window with a source's title and icon
  contract          print the launcher contract (written at X10)
";

pub const VERB_NOT_IN_THIS_BUILD: &str =
    "is not in this build yet; it arrives with its slice (docs/01-PLAN.md)";
pub const UNKNOWN_VERB: &str = "unknown verb";

/// The `info` line labels, printed in this order.
pub const LABEL_CONSOLE: &str = "console:";
pub const LABEL_TITLE_ID: &str = "title id:";
pub const LABEL_TITLE: &str = "title:";
pub const LABEL_VERSION: &str = "version:";
pub const LABEL_CONTENT_ID: &str = "content id:";

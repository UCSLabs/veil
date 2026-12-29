//! Why the Windows firewall check or change did not work.
//!
//! Kept structured, like `posix::GuideDetail`, so [`Failure::text`] translates each reason by its
//! own catalog key and keeps the system's own error text as it is.

/// What went wrong. A `String` holds the operating system's error.
#[cfg_attr(not(windows), allow(dead_code, reason = "Windows firewall only"))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// This program's own path could not be read.
    FindVeil(String),
    StartPowerShell(String),
    TalkToPowerShell(String),
    PowerShell(String),
    /// PowerShell ran, but its answer held no profile and count.
    ReadRules,
    /// The path holds a character that cannot be quoted in a rule.
    UnusablePath,
    /// The person declined Windows' prompt.
    Declined,
    /// `netsh` ended with this exit code, if it had one.
    Netsh(Option<i32>),
}

impl Failure {
    /// The reason in the active UI language; English is the catalog source.
    pub fn text(&self) -> String {
        match self {
            Self::FindVeil(e) => crate::i18n::trf("cannot find Veil: {detail}", &[("detail", e)]),
            Self::StartPowerShell(e) => {
                crate::i18n::trf("cannot start PowerShell: {detail}", &[("detail", e)])
            }
            Self::TalkToPowerShell(e) => {
                crate::i18n::trf("cannot talk to PowerShell: {detail}", &[("detail", e)])
            }
            Self::PowerShell(e) => {
                crate::i18n::trf("PowerShell failed: {detail}", &[("detail", e)])
            }
            Self::ReadRules => crate::i18n::tr("could not read the firewall rules").to_owned(),
            Self::UnusablePath => {
                crate::i18n::tr("Veil's path cannot be used in a rule").to_owned()
            }
            Self::Declined => crate::i18n::tr("Windows did not allow the change").to_owned(),
            Self::Netsh(code) => {
                crate::i18n::trf("netsh failed ({code})", &[("code", &format!("{code:?}"))])
            }
        }
    }
}

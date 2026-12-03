//! Recording and checking human approval of the script.

use crate::document::{ApprovalStatus, VideoSpec};

impl VideoSpec {
    /// Records approval of the script as it stands now. `approved_at` is an
    /// RFC 3339 timestamp supplied by the caller; this crate reads no clock.
    pub fn approve(&mut self, reviewer: &str, approved_at: &str) {
        let pinned = self.script_digest();
        let approval = &mut self.front.human_approval;
        approval.status = ApprovalStatus::Approved;
        approval.reviewer = Some(reviewer.to_string());
        approval.approved_at = Some(approved_at.to_string());
        approval.approved_spec_sha256 = Some(pinned.as_str().to_string());
    }

    /// True when no sign-off is required, or when the script that was
    /// approved is exactly the script as it stands now.
    pub fn is_approved(&self) -> bool {
        let approval = &self.front.human_approval;
        if !approval.require_human_signoff {
            return true;
        }
        approval.status == ApprovalStatus::Approved
            && approval.approved_spec_sha256.as_deref() == Some(self.script_digest().as_str())
    }
}

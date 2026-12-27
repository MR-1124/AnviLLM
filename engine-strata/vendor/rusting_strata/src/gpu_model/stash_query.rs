use super::GpuModel;

impl<'a> GpuModel<'a> {
    /// Whether a prompt would reuse some saved or stashed state without reading its prefix from scratch.
    /// Added by AnviLLM, to decide if the start file has to be restored before the prompt.
    pub fn prefix_reuses(&self, tokens: &[u32], keep: usize) -> bool {
        if self.windowed(self.cur) || keep > tokens.len() {
            return false;
        }
        let prefix = &tokens[..keep];
        let own = self.owner;
        let hit = self.saved_ids.len();
        let stashed = self.sys.as_ref().filter(|_| self.sys_owner == own)
            .map_or(0, |s| if prefix.starts_with(&s.3) { s.3.len() } else { 0 });
        let extends = hit > 0 && hit >= stashed && self.saved_owner == own && prefix.starts_with(&self.saved_ids);
        let parked = self.parked.iter().any(|p| p.owner == own && prefix.starts_with(&p.ids) && self.parked_fits(p));
        extends || stashed > 0 || parked
    }
}

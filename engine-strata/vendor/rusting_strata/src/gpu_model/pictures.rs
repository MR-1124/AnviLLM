use super::*;

impl<'a> GpuModel<'a> {
    /// Takes the draft head back that an image prompt set aside, as the next text prompt would. Added by AnviLLM,
    /// because a saved text state only fits when the head is there.
    pub fn text_again(&mut self) -> anyhow::Result<()> { self.drafts_back() }

    /// `with_vram_room` that gives the expert cache exactly its old size back. `with_vram_room` goes by what the
    /// driver reports as free and keeps `vram_margin` of it, so a cache that was sized with `STRATA_EXPERT_MB`
    /// would stay smaller after every picture. `f` has to free what it took on the card. Added by AnviLLM.
    pub fn with_picture_room<T>(&mut self, need: usize, f: impl FnOnce() -> anyhow::Result<T>) -> anyhow::Result<T> {
        let Some(cache) = self.cache.as_mut().filter(|_| need > 0) else { return f(); };
        self.gpu.sync_freed()?;
        let free = self.gpu.mem_info()?.0;
        if free >= need { return f(); }
        let before = cache.slot_bytes_total();
        if !cache.resize(self.m, &*self.gpu, (before + free).saturating_sub(need))? { return f(); }
        let ready = self.gpu.graph_clear().and_then(|_| self.gpu.sync_freed());
        after_cache_shrink(ready, f, || {
            let small = cache.slot_bytes_total();
            self.gpu.sync_freed()?;
            if let Err(e) = cache.resize(self.m, &*self.gpu, before) {
                cache.resize(self.m, &*self.gpu, small)
                    .or_else(|_| cache.resize(self.m, &*self.gpu, 0))
                    .map_err(|r| anyhow::anyhow!("restoring expert cache failed ({r:#}) after {e:#}"))?;
            }
            self.gpu.graph_clear()?;
            self.gpu.sync_freed()
        })
    }
}

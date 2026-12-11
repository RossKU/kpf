    /// `KpfBiAnswerWithdrawBehind` of a step (one leg or several): whether its end is right on this position as it binds
    /// it, holding `held` when stated (docs/DESIGN-LAYOUT-W3.md, 2.3): the script's own verdict, made as the script makes
    /// it (`mark_end_script`, review IR26-1), wrong where it gives none.
    pub fn step_end_right(&self, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64) -> bool {
        self.mark_end_script(KIND_POSITION_LIQUIDATE, tk, stater_key, Some(outs), held) == Some(true)
    }

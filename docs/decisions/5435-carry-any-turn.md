# 5435 - carry machined stock through any rigid turn

Recommended and taken unattended (worker-2-iss-5435).

- **Chosen:** take the two released branches of LiamJDL (`issue/5435-carry-any-turn` d17716eb0 and `issue/5435-model-stock-block` c2907662a) as one PR, merged with main as they stand (their commits and authors kept). Both were released as free to take.
- **Why:** the work is done, tested and stacked on #5375, which is merged. One PR keeps the model-stock fix with the carry it fixes.
- **Dropped:** split into small PRs. The author's commit order would allow it; it costs one more review round for each PR and the parts do not stand alone (the app commit needs the sim commits).
- **Open:** the line `self.clip_under_kept(&k.body, turn)` in `carry_memory.rs` is not pinned by any test (removing it leaves `stock_sim::carry` lib tests and the `stock_carry` suite green). It only narrows the carried body to what the kept body held; without it the body is larger, never smaller, so the failure side is conservative. A pin is left for a follow-up.

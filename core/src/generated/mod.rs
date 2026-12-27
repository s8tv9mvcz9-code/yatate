//! 機械生成物 — **手で編集しないこと。**
//!
//! Python が SSOT、ここはその写しである（`docs/ime/protocol.md` §5 と同じ規律）。
//! 再生成:
//!
//! ```text
//! python3 scripts/gen_rust_tables.py      # ssot/kyuji.py          → kyuji_table.rs
//! python3 scripts/gen_jisho_tables.py     # core/data/jisho.tsv       → jisho_table.rs
//! python3 scripts/gen_rensetsu_tables.py  # core/data/rensetsu.tsv    → rensetsu_table.rs
//! python3 scripts/gen_kokugo_tables.py    # ssot/kokugo.tsv          → kokugo_table.rs
//! python3 scripts/gen_onbin_tables.py     # core/data/azookey/jisho.tsv → onbin_table.rs
//! python3 scripts/gen_hyouki_tables.py    # core/data/hyouki.tsv      → hyouki_table.rs
//! python3 mcp/scripts/gen_iro.py <bungo-rag/app/synesthesia.py>      → iro_table.rs（別リポの表。CI では回さない）
//! ```
//!
//! いづれも**通信しない**。通信する側（青空文庫からの収穫）は
//! `harvest_jisho.py`・`harvest_rensetsu.py` などに分けてあり、CI では回さない
//! （`docs/ime/artifacts.md`）。
//!
//! 起こす。別々に収穫すると青空文庫のカタログの変化で二つの表が静かにずれ、
//! iOS と Windows で違ふ絵を描くことになる。
//!
//! CI（`core-ci.yml`）は再生成して `git diff --exit-code` することで、
//! 「SSOT を変へたのに写しが古い」を機械的に落とす。

pub mod hyouki_table;
pub mod iro_table;
pub mod jisho_table;
pub mod kokugo_table;
pub mod kyuji_table;
pub mod onbin_table;
pub mod rensetsu_table;

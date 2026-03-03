"""
SQLite deep module — hides all database complexity behind a simple interface.

All SQL lives here. Callers interact only with Pydantic models.
"""

import hashlib
import sqlite3
import threading
import uuid
from datetime import UTC, datetime
from pathlib import Path

from schema import (
    ComparisonPair,
    ComparisonResult,
    ComparisonRunResult,
    FilingRecord,
    ModelEvaluation,
    PredictionRecord,
    PromptRecord,
)

_DEFAULT_DB_PATH = Path(__file__).parent / "earnings.db"

_SCHEMA_SQL = """
CREATE TABLE IF NOT EXISTS filings (
    ticker TEXT NOT NULL,
    accession_no TEXT NOT NULL,
    filing_date TEXT NOT NULL,
    accepted_at TEXT NOT NULL,
    earnings_time TEXT NOT NULL CHECK (earnings_time IN ('PRE_MARKET', 'POST_MARKET')),
    press_release_text TEXT NOT NULL,
    actual_t1d_return REAL,
    actual_t7d_return REAL,
    PRIMARY KEY (ticker, accession_no)
);

CREATE TABLE IF NOT EXISTS predictions (
    ticker TEXT NOT NULL,
    accession_no TEXT NOT NULL,
    model TEXT NOT NULL,
    prompt_id TEXT NOT NULL,
    predicted_t1d_return REAL NOT NULL,
    predicted_t7d_return REAL NOT NULL,
    reasoning TEXT DEFAULT '',
    raw_response TEXT NOT NULL,
    prompt_tokens INTEGER NOT NULL,
    completion_tokens INTEGER NOT NULL,
    queried_at TEXT NOT NULL,
    PRIMARY KEY (ticker, accession_no, model, prompt_id),
    FOREIGN KEY (ticker, accession_no) REFERENCES filings (ticker, accession_no),
    FOREIGN KEY (prompt_id) REFERENCES prompts (id)
);

CREATE TABLE IF NOT EXISTS prompts (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    system_prompt TEXT NOT NULL,
    created_at TEXT NOT NULL,
    last_modified TEXT NOT NULL,
    content_hash TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_predictions_prompt_id ON predictions(prompt_id);
"""

_DEFAULT_PROMPT = (
    "You are a quantitative analyst. You will be given an earnings press release.\n"
    "Predict the stock's short-term price returns after the release.\n\n"
    "CRITICAL: You MUST respond with a valid JSON object containing exactly these three fields:\n"
    '  "reasoning": a concise explanation of the bullish/bearish drivers found in the text\n'
    '  "t1d_return": predicted return on the first trading day (decimal, e.g. 0.05 for +5%)\n'
    '  "t7d_return": predicted return over 7 calendar days (decimal, e.g. -0.03 for -3%)\n\n'
    "Do not include any text, markdown formatting, or preamble outside the JSON object."
)


def _prompt_hash(text: str) -> str:
    """Deterministic full SHA-256 hash for exact collision resistance checking."""
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


class Database:
    """Encapsulates all database operations.

    Usage:
        db = Database()             # uses default path
        db = Database(":memory:")   # for tests
    """

    def __init__(self, db_path: str | Path = _DEFAULT_DB_PATH) -> None:
        self.db_path = str(db_path)
        # For tests, we must share the same in-memory DB across threads per Database instance
        if self.db_path == ":memory:":
            self.db_path = f"file:memdb_{id(self)}?mode=memory&cache=shared"

        self._local = threading.local()
        self._init_schema()

    @property
    def _conn(self) -> sqlite3.Connection:
        if not hasattr(self._local, "conn"):
            is_uri = self.db_path.startswith("file:")
            conn = sqlite3.connect(self.db_path, check_same_thread=False, uri=is_uri)
            conn.row_factory = sqlite3.Row
            if not is_uri:
                conn.execute("PRAGMA journal_mode=WAL")
            conn.execute("PRAGMA foreign_keys=ON")
            self._local.conn = conn
        return self._local.conn

    def _init_schema(self) -> None:
        self._conn.executescript(_SCHEMA_SQL)
        self._migrate_schema()
        # Ensure default prompt exists
        self._ensure_default_prompt()
        self._conn.commit()

    def _migrate_schema(self) -> None:
        columns = [c["name"] for c in self._conn.execute("PRAGMA table_info(prompts)").fetchall()]
        if "name" not in columns:
            self._conn.execute(
                "ALTER TABLE prompts ADD COLUMN name TEXT NOT NULL DEFAULT 'default'"
            )
        if "last_modified" not in columns:
            self._conn.execute(
                "ALTER TABLE prompts ADD COLUMN last_modified TEXT NOT NULL DEFAULT ''"
            )
            self._conn.execute(
                "UPDATE prompts SET last_modified = created_at WHERE last_modified = ''"
            )
        if "content_hash" not in columns:
            self._conn.execute(
                "ALTER TABLE prompts ADD COLUMN content_hash TEXT NOT NULL DEFAULT ''"
            )
            rows = self._conn.execute("SELECT id, system_prompt FROM prompts").fetchall()
            for r in rows:
                self._conn.execute(
                    "UPDATE prompts SET content_hash = ? WHERE id = ?",
                    (_prompt_hash(r["system_prompt"].strip()), r["id"]),
                )
        self._conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_prompts_content_hash ON prompts(content_hash);"
        )

    def _ensure_default_prompt(self) -> None:
        prompt_id = "default"
        existing = self._conn.execute(
            "SELECT id FROM prompts WHERE id = ?", (prompt_id,)
        ).fetchone()
        if not existing:
            now = datetime.now(tz=UTC).isoformat()
            hsh = _prompt_hash(_DEFAULT_PROMPT.strip())
            self._conn.execute(
                "INSERT INTO prompts "
                "(id, name, system_prompt, created_at, last_modified, content_hash) "
                "VALUES (?, ?, ?, ?, ?, ?)",
                (prompt_id, "Default Quant", _DEFAULT_PROMPT, now, now, hsh),
            )

    def close(self) -> None:
        self._conn.close()

    # --- Filings ---

    def upsert_filing(self, filing: FilingRecord) -> None:
        self._conn.execute(
            """
            INSERT INTO filings (
                ticker, accession_no, filing_date, accepted_at,
                earnings_time, press_release_text,
                actual_t1d_return, actual_t7d_return
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT (ticker, accession_no) DO UPDATE SET
                filing_date = excluded.filing_date,
                accepted_at = excluded.accepted_at,
                earnings_time = excluded.earnings_time,
                press_release_text = excluded.press_release_text,
                actual_t1d_return = excluded.actual_t1d_return,
                actual_t7d_return = excluded.actual_t7d_return
            """,
            (
                filing.ticker,
                filing.accession_no,
                filing.filing_date,
                filing.accepted_at,
                filing.earnings_time,
                filing.press_release_text,
                filing.actual_t1d_return,
                filing.actual_t7d_return,
            ),
        )
        self._conn.commit()

    def get_filings(self, ticker: str | None = None) -> list[FilingRecord]:
        if ticker:
            rows = self._conn.execute(
                "SELECT * FROM filings WHERE ticker = ? ORDER BY filing_date DESC", (ticker,)
            ).fetchall()
        else:
            rows = self._conn.execute(
                "SELECT * FROM filings ORDER BY ticker, filing_date DESC"
            ).fetchall()
        return [FilingRecord(**dict(r)) for r in rows]

    def get_filing(self, ticker: str, accession_no: str) -> FilingRecord | None:
        row = self._conn.execute(
            "SELECT * FROM filings WHERE ticker = ? AND accession_no = ?",
            (ticker, accession_no),
        ).fetchone()
        return FilingRecord(**dict(row)) if row else None

    # --- Predictions ---

    def upsert_prediction(self, pred: PredictionRecord) -> None:
        self._conn.execute(
            """
            INSERT INTO predictions (
                ticker, accession_no, model, prompt_id,
                predicted_t1d_return, predicted_t7d_return,
                reasoning, raw_response,
                prompt_tokens, completion_tokens, queried_at
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT (ticker, accession_no, model, prompt_id) DO UPDATE SET
                predicted_t1d_return = excluded.predicted_t1d_return,
                predicted_t7d_return = excluded.predicted_t7d_return,
                reasoning = excluded.reasoning,
                raw_response = excluded.raw_response,
                prompt_tokens = excluded.prompt_tokens,
                completion_tokens = excluded.completion_tokens,
                queried_at = excluded.queried_at
            """,
            (
                pred.ticker,
                pred.accession_no,
                pred.model,
                pred.prompt_id,
                pred.predicted_t1d_return,
                pred.predicted_t7d_return,
                pred.reasoning,
                pred.raw_response,
                pred.prompt_tokens,
                pred.completion_tokens,
                pred.queried_at,
            ),
        )
        self._conn.commit()

    def get_prediction(
        self, ticker: str, accession_no: str, model: str, prompt_id: str
    ) -> PredictionRecord | None:
        row = self._conn.execute(
            "SELECT * FROM predictions"
            " WHERE ticker = ? AND accession_no = ?"
            " AND model = ? AND prompt_id = ?",
            (ticker, accession_no, model, prompt_id),
        ).fetchone()
        return PredictionRecord(**dict(row)) if row else None

    def get_predictions(
        self, ticker: str | None = None, model: str | None = None
    ) -> list[PredictionRecord]:
        query = "SELECT * FROM predictions WHERE 1=1"
        params: list[str] = []
        if ticker:
            query += " AND ticker = ?"
            params.append(ticker)
        if model:
            query += " AND model = ?"
            params.append(model)
        query += " ORDER BY ticker, accession_no, model"
        rows = self._conn.execute(query, params).fetchall()
        return [PredictionRecord(**dict(r)) for r in rows]

    # --- Prompts ---

    def check_duplicate_prompt(self, system_prompt: str) -> str | None:
        """Check if a prompt with the exact content already exists."""
        system_prompt = system_prompt.strip()
        hsh = _prompt_hash(system_prompt)
        row = self._conn.execute(
            "SELECT id FROM prompts WHERE content_hash = ? AND system_prompt = ?",
            (hsh, system_prompt),
        ).fetchone()
        return row["id"] if row else None

    def save_prompt(self, system_prompt: str, name: str | None = None) -> PromptRecord:
        system_prompt = system_prompt.strip()
        dup_id = self.check_duplicate_prompt(system_prompt)
        if dup_id:
            raise ValueError(dup_id)

        prompt_id = str(uuid.uuid4())
        now = datetime.now(tz=UTC).isoformat()
        hsh = _prompt_hash(system_prompt)
        if not name:
            name = f"Prompt {now[:10]}"
        self._conn.execute(
            "INSERT INTO prompts "
            "(id, name, system_prompt, created_at, last_modified, content_hash) "
            "VALUES (?, ?, ?, ?, ?, ?)",
            (prompt_id, name, system_prompt, now, now, hsh),
        )
        self._conn.commit()
        row = self._conn.execute("SELECT * FROM prompts WHERE id = ?", (prompt_id,)).fetchone()
        return PromptRecord(**dict(row))

    def update_prompt(self, prompt_id: str, name: str) -> PromptRecord | None:
        now = datetime.now(tz=UTC).isoformat()
        self._conn.execute(
            "UPDATE prompts SET name = ?, last_modified = ? WHERE id = ?", (name, now, prompt_id)
        )
        self._conn.commit()
        return self.get_prompt(prompt_id)

    def delete_prompt(self, prompt_id: str) -> None:
        self._conn.execute("DELETE FROM prompts WHERE id = ?", (prompt_id,))
        self._conn.commit()

    def get_prompts(self) -> list[PromptRecord]:
        query = """
            SELECT 
                p.*,
                COUNT(DISTINCT pr.model) as model_count,
                COUNT(DISTINCT pr.ticker || pr.accession_no) as filing_count,
                COUNT(pr.prompt_id) as prediction_count
            FROM prompts p
            LEFT JOIN predictions pr ON p.id = pr.prompt_id
            GROUP BY p.id
            ORDER BY p.created_at DESC
        """
        rows = self._conn.execute(query).fetchall()
        return [PromptRecord(**dict(r)) for r in rows]

    def get_prompt(self, prompt_id: str) -> PromptRecord | None:
        query = """
            SELECT 
                p.*,
                COUNT(DISTINCT pr.model) as model_count,
                COUNT(DISTINCT pr.ticker || pr.accession_no) as filing_count,
                COUNT(pr.prompt_id) as prediction_count
            FROM prompts p
            LEFT JOIN predictions pr ON p.id = pr.prompt_id
            WHERE p.id = ?
            GROUP BY p.id
        """
        row = self._conn.execute(query, (prompt_id,)).fetchone()
        return PromptRecord(**dict(row)) if row else None

    def get_default_prompt_id(self) -> str:
        return "default"

    # --- Evaluation ---

    def get_evaluation(
        self, ticker: str | None = None, prompt_id: str | None = None
    ) -> list[ModelEvaluation]:
        """Computes MAE and directional accuracy per model.

        Joins predictions with filings to compare predicted vs. actual returns.
        Only includes filings where actual returns are available.
        """
        query = """
            SELECT
                p.model,
                COUNT(*) as filing_count,
                AVG(ABS(p.predicted_t1d_return - f.actual_t1d_return)) as mae_t1d,
                AVG(ABS(p.predicted_t7d_return - f.actual_t7d_return)) as mae_t7d,
                AVG(CASE
                    WHEN (p.predicted_t1d_return >= 0) = (f.actual_t1d_return >= 0)
                    THEN 1.0 ELSE 0.0
                END) as directional_accuracy_t1d,
                AVG(CASE
                    WHEN (p.predicted_t7d_return >= 0) = (f.actual_t7d_return >= 0)
                    THEN 1.0 ELSE 0.0
                END) as directional_accuracy_t7d
            FROM predictions p
            JOIN filings f ON p.ticker = f.ticker AND p.accession_no = f.accession_no
            WHERE f.actual_t1d_return IS NOT NULL AND f.actual_t7d_return IS NOT NULL
        """
        params: list[str] = []
        if ticker:
            query += " AND p.ticker = ?"
            params.append(ticker)
        if prompt_id:
            query += " AND p.prompt_id = ?"
            params.append(prompt_id)
        query += " GROUP BY p.model ORDER BY mae_t1d ASC"

        rows = self._conn.execute(query, params).fetchall()
        return [
            ModelEvaluation(
                model=r["model"],
                filing_count=r["filing_count"],
                mae_t1d=round(r["mae_t1d"], 6),
                mae_t7d=round(r["mae_t7d"], 6),
                directional_accuracy_t1d=round(r["directional_accuracy_t1d"], 4),
                directional_accuracy_t7d=round(r["directional_accuracy_t7d"], 4),
            )
            for r in rows
        ]

    def get_comparison_details(
        self,
        ticker: str | None = None,
        model: str | None = None,
        prompt_id: str | None = None,
    ) -> list[ComparisonResult]:
        """Returns individual prediction-vs-actual comparisons.

        Joins predictions with filings and computes error deltas so
        callers never need to do the math themselves.
        """
        query = """
            SELECT
                p.ticker,
                p.accession_no,
                p.model,
                p.prompt_id,
                f.filing_date,
                p.predicted_t1d_return,
                p.predicted_t7d_return,
                f.actual_t1d_return,
                f.actual_t7d_return,
                p.reasoning
            FROM predictions p
            JOIN filings f ON p.ticker = f.ticker AND p.accession_no = f.accession_no
            WHERE 1=1
        """
        params: list[str] = []
        if ticker:
            query += " AND p.ticker = ?"
            params.append(ticker)
        if model:
            query += " AND p.model = ?"
            params.append(model)
        if prompt_id:
            query += " AND p.prompt_id = ?"
            params.append(prompt_id)
        query += " ORDER BY f.filing_date DESC, p.model"

        rows = self._conn.execute(query, params).fetchall()
        results: list[ComparisonResult] = []
        for r in rows:
            actual_t1d = r["actual_t1d_return"]
            actual_t7d = r["actual_t7d_return"]
            pred_t1d = r["predicted_t1d_return"]
            pred_t7d = r["predicted_t7d_return"]
            error_t1d = round(abs(pred_t1d - actual_t1d), 6) if actual_t1d is not None else None
            error_t7d = round(abs(pred_t7d - actual_t7d), 6) if actual_t7d is not None else None
            results.append(
                ComparisonResult(
                    ticker=r["ticker"],
                    accession_no=r["accession_no"],
                    model=r["model"],
                    prompt_id=r["prompt_id"],
                    filing_date=r["filing_date"],
                    predicted_t1d_return=pred_t1d,
                    predicted_t7d_return=pred_t7d,
                    actual_t1d_return=actual_t1d,
                    actual_t7d_return=actual_t7d,
                    error_t1d=error_t1d,
                    error_t7d=error_t7d,
                    reasoning=r["reasoning"] or "",
                )
            )
        return results

    def get_top_misses(self, model: str | None = None, limit: int = 5) -> list[ComparisonResult]:
        """Returns predictions with the highest absolute error (T+1).

        Only includes predictions where actual returns are available.
        """
        query = """
            SELECT
                p.ticker,
                p.accession_no,
                p.model,
                f.filing_date,
                p.predicted_t1d_return,
                p.predicted_t7d_return,
                f.actual_t1d_return,
                f.actual_t7d_return,
                p.reasoning,
                ABS(p.predicted_t1d_return - f.actual_t1d_return) as abs_error
            FROM predictions p
            JOIN filings f ON p.ticker = f.ticker AND p.accession_no = f.accession_no
            WHERE f.actual_t1d_return IS NOT NULL
        """
        params: list = []
        if model:
            query += " AND p.model = ?"
            params.append(model)
        query += " ORDER BY abs_error DESC LIMIT ?"
        params.append(limit)

        rows = self._conn.execute(query, params).fetchall()
        results: list[ComparisonResult] = []
        for r in rows:
            actual_t1d = r["actual_t1d_return"]
            actual_t7d = r["actual_t7d_return"]
            pred_t1d = r["predicted_t1d_return"]
            pred_t7d = r["predicted_t7d_return"]
            error_t1d = round(abs(pred_t1d - actual_t1d), 6) if actual_t1d is not None else None
            error_t7d = round(abs(pred_t7d - actual_t7d), 6) if actual_t7d is not None else None
            results.append(
                ComparisonResult(
                    ticker=r["ticker"],
                    accession_no=r["accession_no"],
                    model=r["model"],
                    filing_date=r["filing_date"],
                    predicted_t1d_return=pred_t1d,
                    predicted_t7d_return=pred_t7d,
                    actual_t1d_return=actual_t1d,
                    actual_t7d_return=actual_t7d,
                    error_t1d=error_t1d,
                    error_t7d=error_t7d,
                    reasoning=r["reasoning"] or "",
                )
            )
        return results

    def compare_prompts(
        self, prompt_a_id: str, prompt_b_id: str, filings: list[dict], models: list[str]
    ) -> ComparisonRunResult:
        """Returns side-by-side comparison of two prompts over the given dataset."""
        if not models:
            return ComparisonRunResult(
                prompt_a_id=prompt_a_id,
                prompt_b_id=prompt_b_id,
                dataset_size=0,
                prompt_a_r2_t1d=None,
                prompt_b_r2_t1d=None,
                comparisons=[],
            )

        placeholders = ",".join("?" * len(models))

        query = f"""
            SELECT 
                p_a.ticker, p_a.accession_no, p_a.model,
                f.actual_t1d_return,
                p_a.predicted_t1d_return as pred_a,
                p_b.predicted_t1d_return as pred_b
            FROM predictions p_a
            JOIN predictions p_b 
                ON p_a.ticker = p_b.ticker 
                AND p_a.accession_no = p_b.accession_no 
                AND p_a.model = p_b.model
            JOIN filings f 
                ON p_a.ticker = f.ticker 
                AND p_a.accession_no = f.accession_no
            WHERE p_a.prompt_id = ? 
              AND p_b.prompt_id = ?
              AND f.actual_t1d_return IS NOT NULL
              AND p_a.model IN ({placeholders})
        """
        params = [prompt_a_id, prompt_b_id] + list(models)
        rows = self._conn.execute(query, params).fetchall()

        target_keys = {(f["ticker"], f["accession_no"]) for f in filings}

        pairs = []
        actuals = []
        preds_a = []
        preds_b = []

        for row in rows:
            ticker = row["ticker"]
            acc = row["accession_no"]
            if target_keys and (ticker, acc) not in target_keys:
                continue

            actual = row["actual_t1d_return"]
            pred_a = row["pred_a"]
            pred_b = row["pred_b"]

            error_a = round(abs(pred_a - actual), 6)
            error_b = round(abs(pred_b - actual), 6)

            winning_id = (
                prompt_a_id if error_a < error_b else prompt_b_id if error_b < error_a else None
            )

            pairs.append(
                ComparisonPair(
                    ticker=ticker,
                    accession_no=acc,
                    model=row["model"],
                    actual_t1d_return=actual,
                    prompt_a_pred_t1d=pred_a,
                    prompt_b_pred_t1d=pred_b,
                    prompt_a_error=error_a,
                    prompt_b_error=error_b,
                    winning_prompt_id=winning_id,
                )
            )

            actuals.append(actual)
            preds_a.append(pred_a)
            preds_b.append(pred_b)

        def calc_r2(y_true: list[float], y_pred: list[float]) -> float | None:
            if not y_true:
                return None
            mean_y = sum(y_true) / len(y_true)
            ss_tot = sum((y - mean_y) ** 2 for y in y_true)
            ss_res = sum((y - y_hat) ** 2 for y, y_hat in zip(y_true, y_pred, strict=True))
            if ss_tot == 0.0:
                return 0.0 if ss_res == 0.0 else -1.0
            return 1 - (ss_res / ss_tot)

        r2_a = calc_r2(actuals, preds_a)
        r2_b = calc_r2(actuals, preds_b)

        return ComparisonRunResult(
            prompt_a_id=prompt_a_id,
            prompt_b_id=prompt_b_id,
            dataset_size=len(pairs),
            prompt_a_r2_t1d=round(r2_a, 4) if r2_a is not None else None,
            prompt_b_r2_t1d=round(r2_b, 4) if r2_b is not None else None,
            comparisons=pairs,
        )

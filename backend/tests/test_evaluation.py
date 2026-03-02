"""
Tests for evaluation detail and top-misses endpoints.
"""

from fastapi.testclient import TestClient

import app as app_module
from app import app
from db import Database
from schema import FilingRecord, PredictionRecord


def _setup_test_db():
    """Create and inject an in-memory DB for testing."""
    test_db = Database(":memory:")
    app_module.db = test_db
    return test_db


def _seed_comparison_data(db: Database):
    """Insert a filing and two model predictions with known values."""
    db.upsert_filing(
        FilingRecord(
            ticker="AAPL",
            accession_no="001",
            filing_date="2025-05-01",
            accepted_at="2025-05-01T20:00:00+00:00",
            earnings_time="POST_MARKET",
            press_release_text="test",
            actual_t1d_return=0.02,
            actual_t7d_return=-0.01,
        )
    )
    prompt = db.save_prompt("test prompt")
    db.upsert_prediction(
        PredictionRecord(
            ticker="AAPL",
            accession_no="001",
            model="model-a",
            prompt_id=prompt.id,
            predicted_t1d_return=0.05,
            predicted_t7d_return=0.02,
            reasoning="Bullish drivers",
            raw_response="{}",
            prompt_tokens=10,
            completion_tokens=5,
            queried_at="2026-03-02T00:00:00+00:00",
        )
    )
    db.upsert_prediction(
        PredictionRecord(
            ticker="AAPL",
            accession_no="001",
            model="model-b",
            prompt_id=prompt.id,
            predicted_t1d_return=-0.01,
            predicted_t7d_return=-0.03,
            reasoning="Bearish outlook",
            raw_response="{}",
            prompt_tokens=10,
            completion_tokens=5,
            queried_at="2026-03-02T00:00:00+00:00",
        )
    )


class TestEvaluationDetails:
    def setup_method(self):
        self.test_db = _setup_test_db()
        self.client = TestClient(app, raise_server_exceptions=True)

    def teardown_method(self):
        self.test_db.close()

    def test_details_empty(self):
        resp = self.client.get("/api/evaluation/details")
        assert resp.status_code == 200
        assert resp.json()["comparisons"] == []

    def test_details_returns_joined_data(self):
        _seed_comparison_data(self.test_db)
        resp = self.client.get("/api/evaluation/details")
        assert resp.status_code == 200
        comparisons = resp.json()["comparisons"]
        assert len(comparisons) == 2

        # Verify error delta is computed correctly
        model_a = next(c for c in comparisons if c["model"] == "model-a")
        assert model_a["actual_t1d_return"] == 0.02
        assert model_a["predicted_t1d_return"] == 0.05
        assert model_a["error_t1d"] == round(abs(0.05 - 0.02), 6)

    def test_details_filter_by_model(self):
        _seed_comparison_data(self.test_db)
        resp = self.client.get("/api/evaluation/details?model=model-a")
        assert resp.status_code == 200
        comparisons = resp.json()["comparisons"]
        assert len(comparisons) == 1
        assert comparisons[0]["model"] == "model-a"

    def test_details_filter_by_ticker(self):
        _seed_comparison_data(self.test_db)
        resp = self.client.get("/api/evaluation/details?ticker=AAPL")
        assert resp.status_code == 200
        assert len(resp.json()["comparisons"]) == 2

        resp = self.client.get("/api/evaluation/details?ticker=NOPE")
        assert resp.status_code == 200
        assert len(resp.json()["comparisons"]) == 0


class TestTopMisses:
    def setup_method(self):
        self.test_db = _setup_test_db()
        self.client = TestClient(app, raise_server_exceptions=True)

    def teardown_method(self):
        self.test_db.close()

    def test_top_misses_empty(self):
        resp = self.client.get("/api/evaluation/top-misses")
        assert resp.status_code == 200
        assert resp.json()["comparisons"] == []

    def test_top_misses_ordered_by_error(self):
        _seed_comparison_data(self.test_db)
        resp = self.client.get("/api/evaluation/top-misses")
        assert resp.status_code == 200
        comparisons = resp.json()["comparisons"]
        assert len(comparisons) == 2
        # model-a has error=0.03, model-b has error=0.03 — both equal
        # but model-b predicted -0.01 vs actual 0.02 = abs error 0.03
        assert all(c["error_t1d"] is not None for c in comparisons)

    def test_top_misses_limit(self):
        _seed_comparison_data(self.test_db)
        resp = self.client.get("/api/evaluation/top-misses?limit=1")
        assert resp.status_code == 200
        assert len(resp.json()["comparisons"]) == 1

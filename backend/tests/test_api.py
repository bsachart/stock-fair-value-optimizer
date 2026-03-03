"""
Tests for the FastAPI endpoints using TestClient.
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


class TestFilingsAPI:
    def setup_method(self):
        self.test_db = _setup_test_db()
        self.client = TestClient(app, raise_server_exceptions=True)

    def teardown_method(self):
        self.test_db.close()

    def test_list_filings_empty(self):
        resp = self.client.get("/api/filings")
        assert resp.status_code == 200
        assert resp.json()["filings"] == []

    def test_get_filing_text_not_found(self):
        resp = self.client.get("/api/filings/NOPE/000/text")
        assert resp.status_code == 404

    def test_list_filings_with_data(self):
        self.test_db.upsert_filing(
            FilingRecord(
                ticker="AAPL",
                accession_no="001",
                filing_date="2025-05-01",
                accepted_at="2025-05-01T20:00:00+00:00",
                earnings_time="POST_MARKET",
                press_release_text="Test text",
                actual_t1d_return=0.05,
                actual_t7d_return=-0.02,
            )
        )
        resp = self.client.get("/api/filings")
        assert resp.status_code == 200
        data = resp.json()
        assert len(data["filings"]) == 1
        assert data["filings"][0]["ticker"] == "AAPL"

    def test_get_filing_text(self):
        self.test_db.upsert_filing(
            FilingRecord(
                ticker="AAPL",
                accession_no="001",
                filing_date="2025-05-01",
                accepted_at="2025-05-01T20:00:00+00:00",
                earnings_time="POST_MARKET",
                press_release_text="Full press release content here",
            )
        )
        resp = self.client.get("/api/filings/AAPL/001/text")
        assert resp.status_code == 200
        assert "Full press release content" in resp.json()["press_release_text"]

    def test_list_filings_filter_by_ticker(self):
        self.test_db.upsert_filing(
            FilingRecord(
                ticker="AAPL",
                accession_no="001",
                filing_date="2025-05-01",
                accepted_at="2025-05-01T20:00:00+00:00",
                earnings_time="POST_MARKET",
                press_release_text="AAPL text",
            )
        )
        self.test_db.upsert_filing(
            FilingRecord(
                ticker="MSFT",
                accession_no="002",
                filing_date="2025-05-01",
                accepted_at="2025-05-01T20:00:00+00:00",
                earnings_time="POST_MARKET",
                press_release_text="MSFT text",
            )
        )
        resp = self.client.get("/api/filings?ticker=AAPL")
        assert resp.status_code == 200
        assert len(resp.json()["filings"]) == 1


class TestPromptsAPI:
    def setup_method(self):
        self.test_db = _setup_test_db()
        self.client = TestClient(app, raise_server_exceptions=True)

    def teardown_method(self):
        self.test_db.close()

    def test_list_prompts_has_default(self):
        resp = self.client.get("/api/prompts")
        assert resp.status_code == 200
        prompts = resp.json()["prompts"]
        assert len(prompts) >= 1

    def test_create_prompt(self):
        resp = self.client.post("/api/prompts", json={"system_prompt": "Custom prompt"})
        assert resp.status_code == 201
        assert resp.json()["system_prompt"] == "Custom prompt"

    def test_create_duplicate_prompt(self):
        resp1 = self.client.post("/api/prompts", json={"system_prompt": "Same"})
        assert resp1.status_code == 201

        resp2 = self.client.post("/api/prompts", json={"system_prompt": "  Same  "})
        assert resp2.status_code == 409
        assert "already exists" in resp2.json()["detail"]["message"]
        assert resp2.json()["detail"]["conflicting_id"] == resp1.json()["id"]

    def test_update_and_delete_prompt(self):
        saved = self.client.post("/api/prompts", json={"name": "Old", "system_prompt": "p"}).json()
        assert saved["name"] == "Old"

        updated = self.client.put(f"/api/prompts/{saved['id']}", json={"name": "New"}).json()
        assert updated["name"] == "New"

        delete_resp = self.client.delete(f"/api/prompts/{saved['id']}")
        assert delete_resp.status_code == 204


class TestEvaluationAPI:
    def setup_method(self):
        self.test_db = _setup_test_db()
        self.client = TestClient(app, raise_server_exceptions=True)

    def teardown_method(self):
        self.test_db.close()

    def test_evaluation_empty(self):
        resp = self.client.get("/api/evaluation")
        assert resp.status_code == 200
        assert resp.json()["models"] == []

    def test_evaluation_with_data(self):
        self.test_db.upsert_filing(
            FilingRecord(
                ticker="AAPL",
                accession_no="001",
                filing_date="2025-05-01",
                accepted_at="2025-05-01T20:00:00+00:00",
                earnings_time="POST_MARKET",
                press_release_text="test",
                actual_t1d_return=0.05,
                actual_t7d_return=-0.02,
            )
        )
        prompt = self.test_db.save_prompt("test prompt")
        self.test_db.upsert_prediction(
            PredictionRecord(
                ticker="AAPL",
                accession_no="001",
                model="test/model",
                prompt_id=prompt.id,
                predicted_t1d_return=0.03,
                predicted_t7d_return=0.01,
                reasoning="test",
                raw_response="{}",
                prompt_tokens=10,
                completion_tokens=5,
                queried_at="2026-03-02T00:00:00+00:00",
            )
        )

        resp = self.client.get("/api/evaluation")
        assert resp.status_code == 200
        models = resp.json()["models"]
        assert len(models) == 1
        assert models[0]["model"] == "test/model"
        assert models[0]["filing_count"] == 1

    def test_compare_prompts_endpoint(self):
        self.test_db.upsert_filing(
            FilingRecord(
                ticker="AAPL",
                accession_no="001",
                filing_date="2025-05-01",
                accepted_at="2025-05-01T20:00:00+00:00",
                earnings_time="POST_MARKET",
                press_release_text="test",
                actual_t1d_return=0.05,
                actual_t7d_return=-0.02,
            )
        )
        p1 = self.test_db.save_prompt("P1")
        p2 = self.test_db.save_prompt("P2")

        payload = {
            "prompt_a_id": p1.id,
            "prompt_b_id": p2.id,
            "filings": [{"ticker": "AAPL", "accession_no": "001"}],
            "models": ["test/model"],
        }

        from unittest.mock import patch

        with patch("app._query_llm") as mock_query:
            mock_query.return_value = {
                "parsed": {"t1d_return": 0.05, "t7d_return": -0.02, "reasoning": "ok"},
                "raw": "{}",
                "prompt_tokens": 10,
                "completion_tokens": 5,
            }
            resp = self.client.post("/api/predictions/compare", json=payload)

        assert resp.status_code == 200
        data = resp.json()
        assert data["prompt_a_id"] == p1.id
        assert data["dataset_size"] == 1

    def test_evaluation_with_prompt_filter(self):
        self.test_db.upsert_filing(
            FilingRecord(
                ticker="AAPL",
                accession_no="001",
                filing_date="2025-05-01",
                accepted_at="2025-05-01T20:00:00+00:00",
                earnings_time="POST_MARKET",
                press_release_text="test",
                actual_t1d_return=0.05,
                actual_t7d_return=-0.02,
            )
        )
        prompt1 = self.test_db.save_prompt("test prompt 1")
        prompt2 = self.test_db.save_prompt("test prompt 2")

        # Prediction for Prompt 1 (Good accuracy)
        self.test_db.upsert_prediction(
            PredictionRecord(
                ticker="AAPL",
                accession_no="001",
                model="test/model",
                prompt_id=prompt1.id,
                predicted_t1d_return=0.03,
                predicted_t7d_return=0.01,
                reasoning="test",
                raw_response="{}",
                prompt_tokens=10,
                completion_tokens=5,
                queried_at="2026-03-02T00:00:00+00:00",
            )
        )

        # Prediction for Prompt 2 (Bad accuracy)
        self.test_db.upsert_prediction(
            PredictionRecord(
                ticker="AAPL",
                accession_no="001",
                model="test/model",
                prompt_id=prompt2.id,
                predicted_t1d_return=-0.50,  # Inverted direction
                predicted_t7d_return=-0.50,
                reasoning="test",
                raw_response="{}",
                prompt_tokens=10,
                completion_tokens=5,
                queried_at="2026-03-02T00:01:00+00:00",
            )
        )

        # 1. Unfiltered returns aggregated (or specifically, 2 predictions in the detail)
        # Assuming db.get_evaluation averages across all.
        resp_all = self.client.get("/api/evaluation").json()["models"]
        assert len(resp_all) == 1
        assert resp_all[0]["filing_count"] == 2

        # 2. Filtered by Prompt 1
        resp_p1 = self.client.get(f"/api/evaluation?prompt_id={prompt1.id}")
        data_p1 = resp_p1.json()["models"]
        assert len(data_p1) == 1
        assert data_p1[0]["directional_accuracy_t1d"] == 1.0  # 0.03 and 0.05 have same sign

        # 3. Filtered by Prompt 2
        resp_p2 = self.client.get(f"/api/evaluation?prompt_id={prompt2.id}")
        data_p2 = resp_p2.json()["models"]
        assert len(data_p2) == 1
        assert data_p2[0]["directional_accuracy_t1d"] == 0.0  # -0.50 and 0.05 have diff signs

        # 4. Details filtering
        detail_p1 = self.client.get(f"/api/evaluation/details?prompt_id={prompt1.id}").json()[
            "comparisons"
        ]
        assert len(detail_p1) == 1
        assert detail_p1[0]["prompt_id"] == prompt1.id

        detail_p2 = self.client.get(f"/api/evaluation/details?prompt_id={prompt2.id}").json()[
            "comparisons"
        ]
        assert len(detail_p2) == 1
        assert detail_p2[0]["prompt_id"] == prompt2.id

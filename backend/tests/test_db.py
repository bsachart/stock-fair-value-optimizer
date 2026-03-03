"""
Tests for the Database deep module.
"""

from db import Database
from schema import FilingRecord, PredictionRecord


def _make_filing(**overrides) -> FilingRecord:
    defaults = {
        "ticker": "AAPL",
        "accession_no": "000032019325000055",
        "filing_date": "2025-05-01",
        "accepted_at": "2025-05-01T20:30:21+00:00",
        "earnings_time": "POST_MARKET",
        "press_release_text": "Apple reports Q2 results...",
        "actual_t1d_return": 0.032,
        "actual_t7d_return": -0.011,
    }
    defaults.update(overrides)
    return FilingRecord(**defaults)


def _make_prediction(**overrides) -> PredictionRecord:
    defaults = {
        "ticker": "AAPL",
        "accession_no": "000032019325000055",
        "model": "test-model/v1",
        "prompt_id": "test-prompt",
        "predicted_t1d_return": 0.03,
        "predicted_t7d_return": 0.05,
        "reasoning": "Strong revenue growth",
        "raw_response": '{"t1d_return": 0.03, "t7d_return": 0.05}',
        "prompt_tokens": 100,
        "completion_tokens": 50,
        "queried_at": "2026-03-02T00:00:00+00:00",
    }
    defaults.update(overrides)
    return PredictionRecord(**defaults)


class TestFilings:
    def setup_method(self):
        self.db = Database(":memory:")

    def teardown_method(self):
        self.db.close()

    def test_upsert_and_get_filing(self):
        filing = _make_filing()
        self.db.upsert_filing(filing)

        result = self.db.get_filing("AAPL", "000032019325000055")
        assert result is not None
        assert result.ticker == "AAPL"
        assert result.actual_t1d_return == 0.032

    def test_upsert_updates_existing(self):
        self.db.upsert_filing(_make_filing(actual_t1d_return=0.01))
        self.db.upsert_filing(_make_filing(actual_t1d_return=0.05))

        result = self.db.get_filing("AAPL", "000032019325000055")
        assert result.actual_t1d_return == 0.05

    def test_get_filings_all(self):
        self.db.upsert_filing(_make_filing(ticker="AAPL"))
        self.db.upsert_filing(_make_filing(ticker="MSFT", accession_no="111"))

        results = self.db.get_filings()
        assert len(results) == 2

    def test_get_filings_by_ticker(self):
        self.db.upsert_filing(_make_filing(ticker="AAPL"))
        self.db.upsert_filing(_make_filing(ticker="MSFT", accession_no="111"))

        results = self.db.get_filings("AAPL")
        assert len(results) == 1
        assert results[0].ticker == "AAPL"

    def test_get_filing_not_found(self):
        result = self.db.get_filing("NOPE", "000")
        assert result is None

    def test_filing_null_returns(self):
        filing = _make_filing(actual_t1d_return=None, actual_t7d_return=None)
        self.db.upsert_filing(filing)

        result = self.db.get_filing("AAPL", "000032019325000055")
        assert result.actual_t1d_return is None
        assert result.actual_t7d_return is None


class TestPredictions:
    def setup_method(self):
        self.db = Database(":memory:")
        # Need a filing and prompt for FK
        self.db.upsert_filing(_make_filing())
        self.db.save_prompt("test prompt")

    def teardown_method(self):
        self.db.close()

    def test_upsert_and_get_prediction(self):
        prompts = self.db.get_prompts()
        prompt = next(p for p in prompts if p.system_prompt == "test prompt")
        pred = _make_prediction(prompt_id=prompt.id)
        self.db.upsert_prediction(pred)

        result = self.db.get_prediction("AAPL", "000032019325000055", "test-model/v1", prompt.id)
        assert result is not None
        assert result.predicted_t1d_return == 0.03

    def test_get_predictions_filter_by_ticker(self):
        prompts = self.db.get_prompts()
        prompt = next(p for p in prompts if p.system_prompt == "test prompt")
        self.db.upsert_filing(_make_filing(ticker="MSFT", accession_no="222"))
        self.db.upsert_prediction(_make_prediction(prompt_id=prompt.id))
        self.db.upsert_prediction(
            _make_prediction(ticker="MSFT", accession_no="222", prompt_id=prompt.id)
        )

        results = self.db.get_predictions(ticker="AAPL")
        assert len(results) == 1

    def test_prediction_cache_hit(self):
        prompts = self.db.get_prompts()
        prompt = next(p for p in prompts if p.system_prompt == "test prompt")
        pred = _make_prediction(prompt_id=prompt.id)
        self.db.upsert_prediction(pred)

        existing = self.db.get_prediction("AAPL", "000032019325000055", "test-model/v1", prompt.id)
        assert existing is not None


class TestPrompts:
    def setup_method(self):
        self.db = Database(":memory:")

    def teardown_method(self):
        self.db.close()

    def test_default_prompt_exists(self):
        prompts = self.db.get_prompts()
        assert len(prompts) >= 1

    def test_save_prompt(self):
        prompt = self.db.save_prompt("Custom prompt text")
        assert prompt.id is not None
        assert prompt.system_prompt == "Custom prompt text"

    def test_save_prompt_creates_new_uuid_or_raises(self):
        p1 = self.db.save_prompt("Same prompt")
        try:
            self.db.save_prompt("Same prompt")
            raise AssertionError("Should raise ValueError for dup")
        except ValueError as e:
            assert str(e) == p1.id

    def test_update_and_delete_prompt(self):
        saved = self.db.save_prompt("Find me", name="Old Name")
        updated = self.db.update_prompt(saved.id, name="New Name")
        assert updated.name == "New Name"

        self.db.delete_prompt(saved.id)
        assert self.db.get_prompt(saved.id) is None

    def test_get_prompt_by_id(self):
        saved = self.db.save_prompt("Find me")
        found = self.db.get_prompt(saved.id)
        assert found is not None
        assert found.system_prompt == "Find me"


class TestEvaluation:
    def setup_method(self):
        self.db = Database(":memory:")

    def teardown_method(self):
        self.db.close()

    def test_evaluation_empty(self):
        results = self.db.get_evaluation()
        assert results == []

    def test_evaluation_mae_and_directional(self):
        # Filing with actual returns
        self.db.upsert_filing(_make_filing(actual_t1d_return=0.05, actual_t7d_return=-0.02))
        prompt = self.db.save_prompt("eval prompt")

        # Prediction: t1d correct direction, t7d wrong direction
        self.db.upsert_prediction(
            _make_prediction(
                predicted_t1d_return=0.03,  # correct: both positive
                predicted_t7d_return=0.01,  # wrong: predicted positive, actual negative
                prompt_id=prompt.id,
            )
        )

        results = self.db.get_evaluation()
        assert len(results) == 1
        m = results[0]
        assert m.model == "test-model/v1"
        assert m.filing_count == 1
        assert m.mae_t1d == round(abs(0.03 - 0.05), 6)
        assert m.mae_t7d == round(abs(0.01 - (-0.02)), 6)
        assert m.directional_accuracy_t1d == 1.0  # both positive
        assert m.directional_accuracy_t7d == 0.0  # opposite signs

    def test_evaluation_filter_by_ticker(self):
        self.db.upsert_filing(
            _make_filing(ticker="AAPL", actual_t1d_return=0.05, actual_t7d_return=0.02)
        )
        self.db.upsert_filing(
            _make_filing(
                ticker="MSFT", accession_no="222", actual_t1d_return=-0.03, actual_t7d_return=-0.01
            )
        )
        prompt = self.db.save_prompt("eval prompt")

        self.db.upsert_prediction(_make_prediction(ticker="AAPL", prompt_id=prompt.id))
        self.db.upsert_prediction(
            _make_prediction(ticker="MSFT", accession_no="222", prompt_id=prompt.id)
        )

        all_results = self.db.get_evaluation()
        aapl_results = self.db.get_evaluation(ticker="AAPL")

        assert len(all_results) == 1  # same model
        assert len(aapl_results) == 1
        # AAPL-only should have different metrics
        assert aapl_results[0].filing_count == 1

    def test_evaluation_skips_null_returns(self):
        self.db.upsert_filing(_make_filing(actual_t1d_return=None, actual_t7d_return=None))
        prompt = self.db.save_prompt("eval prompt")
        self.db.upsert_prediction(_make_prediction(prompt_id=prompt.id))

        results = self.db.get_evaluation()
        assert results == []  # skipped because actual returns are null

    def test_compare_prompts_r2(self):
        self.db.upsert_filing(_make_filing(ticker="AAPL", actual_t1d_return=0.05))
        self.db.upsert_filing(
            _make_filing(ticker="MSFT", accession_no="123", actual_t1d_return=-0.02)
        )
        self.db.upsert_filing(
            _make_filing(ticker="TSLA", accession_no="456", actual_t1d_return=0.10)
        )

        p_a = self.db.save_prompt("Prompt A")
        p_b = self.db.save_prompt("Prompt B")

        # Perfect predictions for A
        self.db.upsert_prediction(
            _make_prediction(prompt_id=p_a.id, ticker="AAPL", predicted_t1d_return=0.05)
        )
        self.db.upsert_prediction(
            _make_prediction(
                prompt_id=p_a.id, ticker="MSFT", accession_no="123", predicted_t1d_return=-0.02
            )
        )
        self.db.upsert_prediction(
            _make_prediction(
                prompt_id=p_a.id, ticker="TSLA", accession_no="456", predicted_t1d_return=0.10
            )
        )

        # Terrible predictions for B
        self.db.upsert_prediction(
            _make_prediction(prompt_id=p_b.id, ticker="AAPL", predicted_t1d_return=-0.05)
        )
        self.db.upsert_prediction(
            _make_prediction(
                prompt_id=p_b.id, ticker="MSFT", accession_no="123", predicted_t1d_return=0.02
            )
        )
        self.db.upsert_prediction(
            _make_prediction(
                prompt_id=p_b.id, ticker="TSLA", accession_no="456", predicted_t1d_return=-0.10
            )
        )

        filings = [
            {"ticker": "AAPL", "accession_no": "000032019325000055"},
            {"ticker": "MSFT", "accession_no": "123"},
            {"ticker": "TSLA", "accession_no": "456"},
        ]

        res = self.db.compare_prompts(p_a.id, p_b.id, filings=filings, models=["test-model/v1"])

        assert res.dataset_size == 3
        assert res.prompt_a_r2_t1d == 1.0  # perfect
        assert res.prompt_b_r2_t1d < 0.0  # terrible (negative R2)
        assert len(res.comparisons) == 3
        # Assert winning prompt logic
        assert all(c.winning_prompt_id == p_a.id for c in res.comparisons)

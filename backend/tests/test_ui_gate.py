import base64
import importlib.util
import pathlib
import tempfile
import unittest

SPEC = importlib.util.spec_from_file_location("ui_gate", pathlib.Path(__file__).resolve().parents[2] / "scripts/ui_gate.py")
ui_gate = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(ui_gate)


class UiGateTest(unittest.TestCase):
    def test_filters_ui_files(self):
        block, warn = ui_gate.inspect_ui_changes([
            "frontend/src/App.tsx",
            "frontend/src/styles/app.css",
            "frontend/src/api/rooms.ts",
            "frontend/src/teams/pingModel.ts",
            "frontend/src/teams/Foo.test.tsx",
            "backend/src/main.rs",
        ])
        self.assertEqual(block, ["frontend/src/App.tsx", "frontend/src/styles/app.css"])
        self.assertEqual(warn, ["frontend/src/teams/pingModel.ts"])

    def test_validates_real_images(self):
        png = b"\x89PNG\r\n\x1a\n" + (b"\x00" * 6000)
        b64 = base64.b64encode(png).decode("ascii")
        with tempfile.TemporaryDirectory() as d:
            p = pathlib.Path(d) / "REPORT-test.html"
            p.write_text(f'<img alt="Desktop view" src="data:image/png;base64,{b64}">', encoding="utf-8")
            self.assertEqual(ui_gate.report_has_shots([p]), (True, False))
            p.write_text(
                f'<img alt="Desktop view" src="data:image/png;base64,{b64}">'
                f'<img alt="Mobile 390px" src="data:image/png;base64,{b64}">',
                encoding="utf-8",
            )
            self.assertEqual(ui_gate.report_has_shots([p]), (True, True))

    def test_rejects_tiny_or_fake_images(self):
        fake = base64.b64encode(b"not-an-image" * 600).decode("ascii")
        tiny = base64.b64encode(b"\x89PNG\r\n\x1a\n123").decode("ascii")
        with tempfile.TemporaryDirectory() as d:
            p = pathlib.Path(d) / "REPORT-bad.html"
            p.write_text(
                f'<img alt="desktop" src="data:image/png;base64,{fake}">'
                f'<img alt="mobile" src="data:image/png;base64,{tiny}">',
                encoding="utf-8",
            )
            self.assertEqual(ui_gate.report_has_shots([p]), (False, False))


if __name__ == "__main__":
    unittest.main()

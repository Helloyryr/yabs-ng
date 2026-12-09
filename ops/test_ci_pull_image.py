"""Verify the bounded registry retry without reaching a registry."""
import subprocess
import unittest
from unittest.mock import patch

from ci_pull_image import pull_image


class CiImagePullTest(unittest.TestCase):
    def test_retry_recovers_from_error_and_timeout(self):
        image = "quay.io/centos/centos:stream9"
        command = ["docker", "pull", image]
        results = [
            subprocess.CompletedProcess(command, 1),
            subprocess.TimeoutExpired(command, 90),
            subprocess.CompletedProcess(command, 0),
        ]
        with patch("ci_pull_image.subprocess.run", side_effect=results) as run, patch(
            "ci_pull_image.time.sleep"
        ) as sleep:
            self.assertEqual(pull_image(image), 0)
        self.assertEqual(run.call_count, 3)
        for call in run.call_args_list:
            self.assertEqual(call.args[0], command)
            self.assertEqual(call.kwargs["timeout"], 90)
        self.assertEqual([call.args[0] for call in sleep.call_args_list], [2, 5])

    def test_persistent_pull_error_is_not_reported_as_success(self):
        command = ["docker", "pull", "example.invalid/missing"]
        with patch(
            "ci_pull_image.subprocess.run", return_value=subprocess.CompletedProcess(command, 1)
        ) as run, patch("ci_pull_image.time.sleep") as sleep:
            self.assertEqual(pull_image(command[-1]), 125)
        self.assertEqual(run.call_count, 3)
        self.assertEqual(sleep.call_count, 2)


if __name__ == "__main__":
    unittest.main()

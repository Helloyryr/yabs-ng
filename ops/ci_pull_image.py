"""Pull a public CI image with bounded retries and visible failures."""
import subprocess
import sys
import time


def pull_image(image):
    for delay in (2, 5, 0):
        try:
            result = subprocess.run(["docker", "pull", image], check=False, timeout=90)
            if result.returncode == 0:
                return 0
        except subprocess.TimeoutExpired:
            print(f"Image pull timed out after 90 seconds for {image}", file=sys.stderr)
        if delay:
            print(f"Retrying image pull for {image} in {delay} seconds", file=sys.stderr)
            time.sleep(delay)
    return 125


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("Usage: ci_pull_image.py <image>")
    sys.exit(pull_image(sys.argv[1]))

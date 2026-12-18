#!/usr/bin/env python3
"""Disabled until trusted bundles and sealed observations are implemented.

The CLI always exits 2 with a JSON diagnostic and never reads release inputs.
"""

import json
import sys
import time
from datetime import datetime, timezone


DISABLED_REASON = "release verification disabled: trusted bundle and sealed observations are not implemented"


class InputError(ValueError):
    """Release verification is unavailable."""


def read_rollout_binding(checked_ns):
    """Reject every binding request without inspecting its input."""
    raise InputError(DISABLED_REASON)


def main() -> int:
    checked_ns = time.time_ns()
    try:
        read_rollout_binding(checked_ns)
    except InputError:
        pass
    # No binding result (even if a caller substitutes one) can enable this CLI.
    seconds, nanos = divmod(checked_ns, 1_000_000_000)
    checked = datetime.fromtimestamp(seconds, timezone.utc)
    print(json.dumps({"checked_utc": f"{checked:%Y-%m-%dT%H:%M:%S}.{nanos:09d}+00:00",
                      "ok": False, "error": DISABLED_REASON}))
    return 2


if __name__ == "__main__":
    sys.exit(main())

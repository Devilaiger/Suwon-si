#!/usr/bin/env bash
# Use the same supervised, authenticated launcher from Git Bash.
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cmd.exe /c "$(cygpath -w "$SCRIPT_DIR/run_global_chat.bat")"

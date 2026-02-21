#!/usr/bin/env bash
OUTPUT="codebase_snapshot.txt"
> "$OUTPUT"

find . -name "*.py" | sort | while read -r f; do
    echo "--- $f ---" >> "$OUTPUT"
    cat "$f" >> "$OUTPUT"
    echo -e "\n" >> "$OUTPUT"
done

echo "Snapshot saved to $OUTPUT"
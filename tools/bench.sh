#!/bin/bash
# Run the isolated benchmark. Each process owns a unique output directory.
# Optional CPU affinity lists come from the machine's own NUMA inventory.
set -euo pipefail
genesis=${BIN:-target/release/genesis}
dest=${1:?new results directory}
mkdir "$dest"
for placement in local mixed; do
    for workers in 8 16; do
        var=GENESIS_${placement^^}_$workers
        affinity=${!var:-}
        prefix=()
        label=$placement
        if [[ -n "$affinity" ]];then
            prefix=(taskset --cpu-list "$affinity")
        elif [[ $placement == mixed ]];then
            continue
        else
            label=unbound
        fi
        for side in 256 512; do
            for fixture in silent active simple dense complex contention; do
                "${prefix[@]}" "$genesis" bench "$dest/$label-$workers-$side-$fixture" \
                    "$fixture" "$side" "$workers" "$label" |tee -a "$dest/results.jsonl"
            done
        done
    done
done

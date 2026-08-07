# Brutus `styrene-hub` OOM incident record

## Status

The legacy `styrene-hub` workload was deliberately stopped on 2026-08-07. Argo CD automated reconciliation was disabled for the `styrene-hub` Application, and `styrene-hub/styrene-hub` was scaled to zero. This prevents an automatic GitOps sync from immediately recreating the pod while the incident remains unresolved.

## Evidence captured before shutdown

- Deployment: `styrene-hub/styrene-hub`
- ReplicaSet: `styrene-hub-885df596f`, deployment revision 83
- Image declaration: `ghcr.io/styrene-lab/public-hub:latest`
- Resolved image before shutdown: `ghcr.io/styrene-lab/public-hub@sha256:ac19fc64bd8ffa094be87e1fa6c92dea88c6e1db0c006e3b6f3a6a98b9b023e5`
- Pod age: approximately 99 days
- Restart count before shutdown: **778**
- Last termination reason: `OOMKilled`
- Last exit code: `137`
- Last failed run: 2026-08-06T22:54:43Z through 2026-08-06T22:57:10Z
- Container limit: `768Mi`
- Container request: `192Mi`
- CPU limit/request: `750m` / `75m`
- Deployment strategy: `Recreate`
- Image pull policy: `Always`
- Liveness check: `pgrep -f styrened`
- Readiness check: TCP port 4242
- Persistent mounts: Reticulum, NomadNet, LXMF, and Styrene data PVCs

At shutdown, the Deployment reached zero desired replicas and no matching pod remained. The Argo CD Application became intentionally `OutOfSync` with automated reconciliation absent.

## What the evidence establishes

The Kubernetes runtime repeatedly killed the main container for exceeding its 768 MiB cgroup memory limit. The restart count shows this was chronic rather than a one-off failure. It does **not** establish which process, allocation, workload, or input caused growth.

The mutable `latest` image declaration weakens provenance. The resolved digest above identifies the final observed binary, but prior restarts may have run other digests because `imagePullPolicy: Always` was enabled.

The broad process-only liveness check could report healthy while memory consumption was pathological. No memory telemetry, heap profile, cgroup sample, or application diagnostic was captured in this repository before shutdown.

## Investigation questions

1. Does resident memory grow monotonically with uptime, message volume, routing-table size, retained LXMF state, or NomadNet content?
2. Which process in the image owns the memory: `styrened`, Reticulum, NomadNet, LXMF, or another child?
3. Is memory retained in Python objects, native allocations, caches, queues, mmap-backed files, or subprocesses?
4. Does persisted state trigger a large startup load or repeated in-memory duplication?
5. Did the resolved image digest change during the 99-day pod lifetime?
6. Are malformed, cyclic, or unexpectedly large network messages able to cause unbounded allocation?
7. Are retry queues or unreachable peers retained indefinitely?
8. Is 768 MiB below a stable working set, or would raising it only delay the same leak?

## Required evidence before restart

Do not restore the workload by simply increasing its limit. A bounded diagnostic restart should use:

- an immutable image digest;
- memory request equal to a measured baseline and a deliberately selected limit;
- container and process RSS sampling at a short interval;
- cgroup `memory.current`, `memory.events`, and `memory.stat` capture;
- process inventory and per-process RSS/PSS;
- application counters for peers, queues, messages, and retained records;
- automatic evidence export before expected limit exhaustion;
- a finite observation window and explicit stop condition;
- preserved copies of relevant configuration and sanitized state metadata.

Useful correlation points are startup, peer connection/disconnection, message ingestion, reconciliation cycles, and persistent-state scans. If Python is involved, add `tracemalloc` snapshots or an equivalent allocator profiler. If native memory dominates, use PSS/smaps and a native allocator or sampling profiler.

## Recovery control

To keep the Hub down, preserve both controls:

```text
Argo CD Application styrene-hub: automated sync disabled
Deployment styrene-hub/styrene-hub: replicas = 0
```

Before re-enabling Argo automation, commit the intended stopped or diagnostic state to the GitOps source. Otherwise the next synchronization can restore the old replica count and mutable image declaration.

export const answer = `# Search API v1.8

The canary is serving **5% of traffic**. Compare the [latency figures](#latency) before the next rollout.

## Release checklist

1. Build the container image
2. Deploy to staging
   - Run the smoke tests
   - Check the cache hit rate
3. Start the canary

## Latency

| Version | Median | p99 |
|---------|-------:|----:|
| v1.7 | 42 ms | 380 ms |
| v1.8 | 43 ms | **760 ms** |

- [x] Compare traces by version
- [ ] Remove the second query on cache misses

> [!WARNING]
> Hold traffic at 5% until p99 recovers.

\`\`\`sh
kubectl rollout status deploy/search
\`\`\`
`;
export const linked = `# Release checklist

Start with [the build](#the-build), then check [the rollout](#rollot).

## The build

- Build the image using [CI](https://example.com/builds)
- Run the [smoke tests](#Tests)

![](latency.png)

## Rollout

Compare p99 with [the previous release](#previous-release).

## Notes

Use the same search query for both versions.

## Notes

Check [the dashboard](<tel:>) or [read the logs]().
`;

export const answer = `# Moving the photo library

The move takes **about two hours**, most of it copying. Check there is [enough space](https://support.apple.com/guide/photos/welcome/mac) first.

## In order

1. Quit Photos on every Mac
2. Copy the library to the new disk
   - Leave the original where it is
   - Do not open either copy yet
3. Hold \`⌥\` while opening Photos, and choose the copy

## How long it takes

| Step | Time | Can be undone |
|------|-----:|:-------------:|
| Copy | 90 min | Yes |
| Check | 20 min | Yes |
| Delete the original | 1 min | **No** |

- [x] Back up
- [ ] Copy the library

> [!WARNING]
> Keep the original until you have checked the copy.

\`\`\`sh
du -sh ~/Pictures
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

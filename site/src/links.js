// Fictional excerpts shared by the sample notebook and the Links reader.
export const pages = [
  {
    id: 'latency', collection: 'APIs', title: 'The deploy that doubled p99',
    site: 'tracepoint.example', tag: 'latency',
    intro: 'The median response time barely moved. Then we split the traces by version and found a second database call on every cache miss.',
    code: 'GET /search    median      p99\nv1.7.0           42ms    380ms\nv1.8.0           43ms    760ms',
    highlight: 'Compare the slowest requests on each version before you send more traffic to the new one.'
  },
  {
    id: 'build', collection: 'Rust', title: 'A faster Rust feedback loop',
    site: 'borrowed.example', tag: 'cargo',
    intro: 'I was waiting for the whole workspace to link after every change to the parser. Most of the time I just needed a type error and a line number.',
    code: 'cargo check -p parser\ncargo test -p parser --lib',
    highlight: 'Run the smallest check that answers your question. Save the full workspace build for the end.'
  },
  {
    id: 'rollout', collection: 'DevOps', title: 'Rolling back a Kubernetes release',
    site: 'podlog.example', tag: 'kubernetes',
    intro: 'Revision 18 passed its health checks, but search requests were timing out. We checked which image was running before choosing a rollback target.',
    code: 'kubectl rollout history deploy/search\nkubectl rollout status deploy/search',
    highlight: 'A rollout restores the pod template. It won’t undo a database migration.'
  },
  {
    id: 'retry', collection: 'APIs', title: 'One timeout, two build jobs',
    site: 'queueing.example', tag: 'retries',
    intro: 'The build started, but the client lost the response. When it retried the request, the queue accepted a second copy of the same job.',
    code: 'POST /builds\nIdempotency-Key: build-1842',
    highlight: 'Give each build a unique key and reuse it on every retry so the server can recognise the same job.'
  }
];

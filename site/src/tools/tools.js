// The tools, in the order of the sidebar. The icons are drawn as the app's are: 16 by 16, a 1.4 line.
export const tools = [
  { id: 'copy-markdown', name: 'Copy to other apps', icon: '<path d="M8 9.5V1.8M5.4 4.2 8 1.6l2.6 2.6"/><path d="M5.5 6.6H4.3a1 1 0 0 0-1 1v5.6a1 1 0 0 0 1 1h7.4a1 1 0 0 0 1-1V7.6a1 1 0 0 0-1-1h-1.2"/>',
    about: 'Take an answer from ChatGPT or Claude to Word, Google Docs, email or Slack, without the asterisks.',
    title: 'Copy markdown to Word, Google Docs and Slack', description: 'Paste markdown, such as an answer from ChatGPT or Claude, and copy it ready for Word, Google Docs, email or Slack. It runs in your browser.' },
  { id: 'preview', name: 'Read and export', icon: '<path d="M8 4.2C6.7 3.1 4.8 2.8 2 3v9.3c2.8-.2 4.7.1 6 1.2 1.3-1.1 3.2-1.4 6-1.2V3c-2.8-.2-4.7.1-6 1.2zM8 4.2v9.3"/>',
    about: 'See a markdown file as it reads, find your way by its headings and save it as a web page.',
    title: 'Markdown preview and HTML export', description: 'Read a markdown file in your browser, see its contents and save it as a web page.' },
  { id: 'tables', name: 'Tables', icon: '<rect x="2" y="3" width="12" height="10" rx="1.5"/><path d="M2 6.5h12M2 9.75h12M7 3v10"/>',
    about: 'Make a markdown table from a spreadsheet, CSV or JSON, edit it as a grid and take it away in six formats.',
    title: 'Markdown table editor and converter', description: 'Turn a spreadsheet, CSV or JSON into a markdown table, edit it as a grid, and copy it as markdown, CSV, JSON, HTML or LaTeX.' },
  { id: 'links', name: 'Check links', icon: '<path d="M6.7 9.3a2.7 2.7 0 0 0 3.9 0l2.2-2.2a2.75 2.75 0 0 0-3.9-3.9l-.9.9M9.3 6.7a2.7 2.7 0 0 0-3.9 0L3.2 8.9a2.75 2.75 0 0 0 3.9 3.9l.9-.9"/>',
    about: 'Find links to headings that are not there, repeated headings and images with no description.',
    title: 'Markdown link and heading checker', description: 'Find broken links to headings, repeated headings and images without a description in a markdown file.' },
  { id: 'diagrams', name: 'Diagrams', icon: '<rect x="5.5" y="2" width="5" height="3.5" rx="1"/><rect x="1.5" y="10.5" width="5" height="3.5" rx="1"/><rect x="9.5" y="10.5" width="5" height="3.5" rx="1"/><path d="M8 5.5V8M4 10.5V8h8v2.5"/>',
    about: 'Edit a Mermaid diagram where it is drawn, or as source, and save it as a picture.',
    title: 'Mermaid diagram editor', description: 'Edit a Mermaid diagram in your browser by clicking, typing and dragging in the drawing, mend the labels that stop it drawing, and save it as PNG or SVG.' },
  { id: 'front-matter', name: 'Front matter', icon: '<path d="M2.5 3h11M2.5 8.5h11M4.5 5.75h4M2.5 11h11M2.5 13.5h7"/>',
    about: 'Write or correct the title, date and tags at the top of a file, as YAML, TOML or JSON.',
    title: 'Front matter editor for YAML, TOML and JSON', description: 'Write, check and convert the front matter at the top of a markdown file, as YAML, TOML or JSON.' },
];
export const notes = '<rect x="3" y="2" width="10" height="12" rx="2"/><path d="M5.5 5.5h5M5.5 8h5M5.5 10.5h3"/>';

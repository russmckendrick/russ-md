// A small, deterministic conversation about Release.md. No storage or model calls.
export function sample() {
  const tasks = ['Run smoke tests', 'Check API latency'].map(text => ({text, done:false}));
  function reply(request, level) {
    const text = request.trim().replace(/[?.!]+$/, '');
    if (level === 'off') return 'Access is off. Choose an access level below the sample note to let me read it.';
    if (/\b(diary|private|journal)\b/i.test(text)) return 'That folder is private. I can’t open it at any access level.';
    if (/\b(delete|remove|erase)\b/i.test(text)) return 'I can’t delete a note. Try asking me to tick off a task.';
    const add = text.match(/^(?:please |can you |could you )?(?:add|remember|remind me to)\s+(?:a task to |a task[: ]+)?(.+?)(?: to (?:my |the )?(?:release )?list)?$/i);
    if (add) {
      if (level === 'read') return 'I can only read this note. Choose Read and add, then ask again.';
      const item = add[1].trim();
      if (tasks.some(t => t.text.toLowerCase() === item.toLowerCase())) return 'That’s already on the list.';
      if (tasks.length >= 8) return 'The sample list is full. Reset the demo to start again.';
      tasks.push({text:item,done:false});
      return 'Added “' + item + '” to Release.md.';
    }
    const tick = text.match(/\b(untick|uncheck|tick|check off|mark|complete)\s+(.+)/i);
    if (tick) {
      if (level !== 'edit') return 'Ticking a task changes existing text. Choose Full editing and try again.';
      const name = tick[2].replace(/^(off |the )+/i,'').replace(/ (as )?(done|complete|finished)$/i,'').toLowerCase();
      const matches = tasks.filter(t => t.text.toLowerCase().includes(name));
      if (matches.length !== 1) return 'Which task? Try “Tick smoke tests” or use the full task name.';
      const task = matches[0];
      task.done = !/^un/i.test(tick[1]);
      return (task.done ? 'Ticked' : 'Unticked') + ' “' + task.text + '”.';
    }
    if (/\b(traffic|percent|percentage|review|how much)\b/i.test(text)) return 'Send 5% of traffic to v1.8 and review after 15 minutes, according to Release.md.';
    if (/\b(left|forgot|need|tasks?|todo|list|checklist)\b/i.test(text)) {
      const left = tasks.filter(t => !t.done).map(t => t.text);
      return left.length ? 'Still to do — ' + left.join(' · ') : 'Everything on your list is ticked off.';
    }
    if (/\b(when|time|deploy|deployment|release|plan)\b/i.test(text)) return 'The search API deploy starts at 11:20, according to Release.md.';
    return 'Try “When do we deploy?”, “Add rollback test” or “Tick smoke tests”.';
  }
  return {tasks, reply};
}

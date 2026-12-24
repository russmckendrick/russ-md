// A small, deterministic conversation about Saturday.md. No storage or model calls.
export function sample() {
  const tasks = ['Pack the camera', 'Fill the flask'].map(text => ({text, done:false}));
  function reply(request, level) {
    const text = request.trim().replace(/[?.!]+$/, '');
    if (level === 'off') return 'Access is off. Choose an access level below the sample note to let me read it.';
    if (/\b(diary|private|journal)\b/i.test(text)) return 'That folder is private. I can’t open it at any access level.';
    if (/\b(delete|remove|erase)\b/i.test(text)) return 'I can’t delete a note. Try asking me to tick off a task.';
    const add = text.match(/^(?:please |can you |could you )?(?:add|remember|remind me to)\s+(?:a task to |a task[: ]+)?(.+?)(?: to (?:my |the )?(?:packing )?list)?$/i);
    if (add) {
      if (level === 'read') return 'I can only read this note. Choose Read and add, then ask again.';
      const item = add[1].trim();
      if (tasks.some(t => t.text.toLowerCase() === item.toLowerCase())) return 'That’s already on the list.';
      if (tasks.length >= 8) return 'The sample list is full. Reset the demo to start again.';
      tasks.push({text:item,done:false});
      return 'Added “' + item + '” to Saturday.md.';
    }
    const tick = text.match(/\b(untick|uncheck|tick|check off|mark|complete)\s+(.+)/i);
    if (tick) {
      if (level !== 'edit') return 'Ticking a task changes existing text. Choose Full editing and try again.';
      const name = tick[2].replace(/^(off |the )+/i,'').replace(/ (as )?(done|complete|finished)$/i,'').toLowerCase();
      const matches = tasks.filter(t => t.text.toLowerCase().includes(name));
      if (matches.length !== 1) return 'Which task? Try “Tick camera” or use the full task name.';
      const task = matches[0];
      task.done = !/^un/i.test(tick[1]);
      return (task.done ? 'Ticked' : 'Unticked') + ' “' + task.text + '”.';
    }
    if (/\b(tide|tides)\b/i.test(text)) return 'Low tide is at 11:20, according to Saturday.md.';
    if (/\b(meet|meeting|where|when|time|lighthouse|walk|plan|saturday)\b/i.test(text)) return 'Meet at the lighthouse at 10:00. Low tide is at 11:20.';
    if (/\b(pack|packing|left|forgot|need|tasks?|todo|list|bring|take)\b/i.test(text)) {
      const left = tasks.filter(t => !t.done).map(t => t.text);
      return left.length ? 'Still to do — ' + left.join(' · ') : 'Everything on your list is ticked off.';
    }
    return 'This demo knows the walk and the packing list. Try “When do we meet?”, “Add a map” or “Tick camera”.';
  }
  return {tasks, reply};
}

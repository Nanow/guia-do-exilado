/**
 * Gera public/data/quests.json com as missões da campanha e suas recompensas oficiais,
 * a partir da página Quest do poe2db.tw (inglês e português, na mesma ordem).
 * Uso: node scripts/import-poe2db-quests.mjs
 */
import fs from 'node:fs';
import path from 'node:path';

const UA = { 'User-Agent': 'guia-do-exilado-data-import (open source, github.com/Nanow/guia-do-exilado)' };

function toLines(html) {
  return html
    .replace(/<script[\s\S]*?<\/script>/g, '')
    .replace(/<style[\s\S]*?<\/style>/g, '')
    .replace(/<br\s*\/?>/g, '\n')
    .replace(/<\/(div|tr|li|h\d|p|td)>/g, '\n')
    .replace(/<[^>]+>/g, ' ')
    .replace(/&nbsp;/g, ' ')
    .replace(/&#0?39;|&apos;/g, "'")
    .replace(/&quot;/g, '"')
    .replace(/&amp;/g, '&')
    .split('\n')
    .map((l) => l.replace(/[ \t]+/g, ' ').trim())
    .filter(Boolean);
}

/** Missão = [nome, Normal|Optional, Ato/Interlúdio, (Reward: ...)?, descrição?] */
function parse(lines, words) {
  const quests = [];
  for (let i = 0; i + 2 < lines.length; i++) {
    const kind = lines[i + 1];
    const act = lines[i + 2];
    if (!words.kind.includes(kind) || !words.act.test(act)) continue;
    const q = { name: lines[i], optional: kind === words.kind[1], act, reward: '' };
    let j = i + 3;
    if (lines[j] && words.reward.test(lines[j])) {
      q.reward = lines[j].replace(words.reward, '').trim().replace(/\s+,/g, ',');
      j++;
    }
    quests.push(q);
  }
  return quests;
}

async function get(lang) {
  const res = await fetch(`https://poe2db.tw/${lang}/Quest`, { headers: UA });
  if (!res.ok) throw new Error(lang + ' ' + res.status);
  return toLines(await res.text());
}

const en = parse(await get('us'), { kind: ['Normal', 'Optional'], act: /^(Act \d|Interlude)/, reward: /^Reward:\s*/ });
await new Promise((r) => setTimeout(r, 800));
const ptLines = await get('pt');
// Descobre as palavras em português olhando a mesma posição da primeira missão.
const pt = parse(ptLines, { kind: ['Normal', 'Opcional'], act: /^(Ato \d|Interlúdio)/, reward: /^Recompensa:\s*/ });

const out = en.map((q, i) => ({
  name: q.name,
  namePt: pt[i]?.name,
  act: q.act,
  optional: q.optional,
  reward: q.reward || undefined,
  rewardPt: pt[i]?.reward || undefined,
}));
fs.writeFileSync(
  path.resolve('public/data/quests.json'),
  JSON.stringify({ _source: 'Missões e recompensas de poe2db.tw (/us/Quest e /pt/Quest).', quests: out }, null, 1),
);
console.log('missões EN', en.length, 'PT', pt.length);
for (const q of out.filter((q) => /^Act [1-3]/.test(q.act)).slice(0, 60)) console.log(q.act, '|', q.optional ? 'opc' : '   ', '|', q.name, '→', q.reward ?? '-', '||', q.namePt, '→', q.rewardPt ?? '-');

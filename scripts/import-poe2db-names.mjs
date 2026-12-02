/**
 * Gera public/data/names-pt.json (inglês → português) a partir das páginas em /pt/ do poe2db.tw:
 * - classes de item (Gloves → Luvas), bases (Sirenscale Gloves → ...), áreas (The Riverbank → Margem do Rio).
 * Faz uma requisição por vez, com pausa, para não sobrecarregar o site. Crédito no NOTICE.md.
 *
 * Uso: node scripts/import-poe2db-names.mjs
 */
import fs from 'node:fs';
import path from 'node:path';

const BASE = 'https://poe2db.tw/pt/';
const UA = { 'User-Agent': 'guia-do-exilado-data-import (open source, github.com/Nanow/guia-do-exilado)' };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const CATEGORIES = [
  'Claws', 'Daggers', 'Wands', 'One_Hand_Swords', 'One_Hand_Axes', 'One_Hand_Maces', 'Sceptres', 'Spears', 'Flails',
  'Bows', 'Staves', 'Two_Hand_Swords', 'Two_Hand_Axes', 'Two_Hand_Maces', 'Quarterstaves', 'Crossbows', 'Traps', 'Talismans',
  'Quivers', 'Shields', 'Bucklers', 'Foci', 'Gloves', 'Boots', 'Body_Armours', 'Helmets', 'Amulets', 'Rings', 'Belts',
  'Life_Flasks', 'Mana_Flasks', 'Charms', 'Stackable_Currency', 'Omen', 'Waystones', 'Tablet', 'Jewels', 'Relics',
  'Skill_Gems', 'Support_Gems', 'Spirit_Gems',
];

const decode = (s) =>
  s
    .replace(/&#0?39;|&apos;/g, "'")
    .replace(/&amp;/g, '&')
    .replace(/&quot;/g, '"')
    .trim();
const slugToName = (slug) => decodeURIComponent(slug).replace(/_/g, ' ').trim();

async function get(page) {
  const res = await fetch(BASE + page, { headers: UA });
  if (!res.ok) return null;
  return res.text();
}

const classes = {};
const bases = {};
const areas = {};

for (const cat of CATEGORIES) {
  const html = await get(cat);
  await sleep(600);
  if (!html) {
    console.warn('falhou', cat);
    continue;
  }
  const title = /<title>([^<]+?) - PoE2DB/.exec(html);
  if (title) classes[slugToName(cat)] = decode(title[1]);
  let n = 0;
  for (const m of html.matchAll(/<a class="(?:whiteitem|uniqueitem|currencyitem|gemitem|item_currency)[^"]*"[^>]*href="([^"#?]+)"[^>]*>([^<]{2,80})<\/a>/g)) {
    const en = slugToName(m[1]);
    const pt = decode(m[2]);
    if (en && pt && !bases[en]) {
      bases[en] = pt;
      n++;
    }
  }
  console.log(cat, '→', classes[slugToName(cat)], n, 'bases');
}

// Únicos: <a class="UniqueItem" href="/pt/Mageblood"><span class="uniqueName">Sangue Mágico</span>
const uniques = {};
const uhtml = await get('Unique_item');
await sleep(600);
if (uhtml) {
  for (const m of uhtml.matchAll(/href="\/pt\/([^"#?]+)"><span class="uniqueName">([^<]+)<\/span>/g)) {
    const en = slugToName(m[1]);
    if (!uniques[en]) uniques[en] = decode(m[2]);
  }
}
console.log('únicos', Object.keys(uniques).length);

const areaData = JSON.parse(fs.readFileSync(path.resolve('public/data/areas.json'), 'utf8'));
const slug = (name) => encodeURIComponent(name.replace(/ /g, '_')).replace(/%27/g, "'");
for (const a of areaData.areas) {
  if (areas[a.name]) continue;
  // No poe2db várias áreas têm "The" no começo (ex.: The Bone Pits).
  for (const candidate of [a.name, 'The ' + a.name, a.name.replace(/^The /, '')]) {
    const html = await get(slug(candidate));
    await sleep(500);
    const title = html && /<title>([^<]+?) - PoE2DB/.exec(html);
    if (title) {
      areas[a.name] = decode(title[1]);
      break;
    }
  }
}
console.log('áreas', Object.keys(areas).length, '/', areaData.areas.length);

const out = {
  _source: 'Nomes em português extraídos de poe2db.tw (/pt/), que por sua vez vêm dos dados do jogo.',
  classes,
  bases,
  uniques,
  areas,
};
fs.writeFileSync(path.resolve('public/data/names-pt.json'), JSON.stringify(out, null, 1));
console.log('classes', Object.keys(classes).length, 'bases', Object.keys(bases).length, 'únicos', Object.keys(uniques).length, 'áreas', Object.keys(areas).length);

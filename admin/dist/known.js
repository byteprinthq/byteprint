// What belongs together. An extension that is not named here stands under Tools.
const groups = {
    games: ['versions', 'market', 'worlds', 'players', 'config', 'motd', 'network', 'saves', 'terraria', 'arktools', 'rusttools', 'cfxtools', 'satisfactorytools', 'zomboidtools', 'eggs', 'library'],
    files: ['files', 'trash', 'backups-plus', 'databases-plus', 'importer'],
    people: ['staff', 'signin', 'signup', 'support', 'news', 'pages'],
    net: ['subdomains', 'proxy', 'node'],
    shop: ['shop', 'zrzurbot', 'plans', 'splitter'],
    look: ['roost', 'languages', 'seasons'],
    tools: [],
};
export const order = Object.keys(groups);
export const groupOf = (id) => order.find((name) => groups[name].includes(id)) ?? 'tools';
export const byPurpose = (all) => order.map((name) => [name, all.filter((one) => groupOf(one.id) === name).sort((a, b) => place(name, a.id) - place(name, b.id))]).filter(([, some]) => some.length > 0);
const place = (name, id) => (groups[name].indexOf(id) + 1 || 99);

/** Everything there is for one game. A kit of the list with the same name goes first. */
export const sets = {
    minecraft: ['versions', 'market', 'worlds', 'players', 'config', 'motd', 'network'],
    rust: ['rusttools', 'players', 'config', 'saves'],
    ark: ['arktools', 'players', 'config', 'saves'],
    zomboid: ['zomboidtools', 'players', 'config', 'saves'],
    satisfactory: ['satisfactorytools', 'config', 'saves'],
    fivem: ['cfxtools', 'players', 'config'],
};
export const gameNames = {
    minecraft: 'Minecraft', rust: 'Rust', ark: 'ARK', zomboid: 'Project Zomboid', satisfactory: 'Satisfactory', fivem: 'FiveM',
    'minecraft-java': 'Minecraft Java', 'minecraft-bedrock': 'Minecraft Bedrock', 'minecraft-proxy': 'Minecraft Proxy', 'ark-se': 'ARK Evolved', 'ark-sa': 'ARK Ascended', palworld: 'Palworld',
    cs2: 'Counter-Strike 2', garrysmod: "Garry's Mod", source: 'Source', valheim: 'Valheim', terraria: 'Terraria', '7dtd': '7 Days to Die', factorio: 'Factorio', dayz: 'DayZ', arma: 'Arma',
    enshrouded: 'Enshrouded', vrising: 'V Rising', unturned: 'Unturned', conan: 'Conan Exiles', dst: "Don't Starve Together", hytale: 'Hytale', squad: 'Squad', scpsl: 'SCP: Secret Laboratory',
};

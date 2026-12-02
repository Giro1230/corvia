/** Each CLI's colour: agent avatars, the office view's monitors. Kept clear of the
 *  state colours (mint = your turn, lamp = live, alarm = failed). */
export const CLI_COLOR: Record<string, string> = { claude: '#c9a7f5', codex: '#dfe6ec', agy: '#8ab4f8' }
export const cliColor = (cli?: string | null) => (cli && CLI_COLOR[cli]) || '#7b8894'

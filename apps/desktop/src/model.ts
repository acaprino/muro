import type { Plugin, Snapshot, Target, Plan, Operation, InstalledPlugin } from './types.ts';
import { plural } from './words.ts';
export interface PluginStatus { kind:string; label:string; tone:string }
const status=(kind:string,label:string,tone:string):PluginStatus=>({kind,label,tone});
/** What the snapshot holds about one plugin on one target; the plugin state and the cell read it the same way. */
const readable=(t:Target,s:Snapshot)=>s.inventory.some(i=>i.target_id===t.id&&i.complete&&i.supported);
const distributionFor=(p:Plugin,t:Target)=>p.distributions.find(d=>d.harness===t.harness&&d.path);
const installedOn=(p:Plugin,t:Target,s:Snapshot)=>s.inventory.find(i=>i.target_id===t.id)?.plugins.find(i=>!i.component && (i.registry_id||i.id)===p.id);
const instructionsOf=(p:Plugin,s:Snapshot)=>s.custom_instructions?.find(i=>i.plugin_id===p.id);
/** A plan counts only for the registry revision it was made for: another revision is as good as none. */
export const currentPlan=(s:Snapshot,plan:Plan|null)=>plan&&plan.revision===s.registry.revision?plan:null;
export interface HeldPlan { plan:Plan; observation:string|null }
export const planObservation=(snapshot:Snapshot|null):string|null=>snapshot?.sync.observation??snapshot?.sync.plan?.id??null;
/** A plan response is newer than the snapshot preceding its request, until the service publishes another observation. */
export function displayedPlan(snapshot:Snapshot|null,held:HeldPlan|null):Plan|null {
  if(!snapshot) return null;
  const plan=held&&held.observation===planObservation(snapshot)?held.plan:snapshot.sync.plan??null;
  return currentPlan(snapshot,plan);
}
/** What the service recorded for the last full plan, while it is of the snapshot's revision. A window that was just opened, or whose registry a background check or the tray moved, holds no plan of this revision: the record is then all it knows of the changes. */
const recorded=(s:Snapshot)=>s.sync.revision===s.registry.revision&&s.sync.pending!==null?s.sync:null;
export function pluginState(plugin:Plugin,snapshot:Snapshot):PluginStatus {
  const targets=snapshot.registry.targets.filter(t=>t.enabled&&plugin.targets.includes(t.id));
  if(!targets.length) return status('unassigned','No harness chosen','muted');
  if(plugin.project_source_error) return status('unknown','Check plugin source','warn');
  const instructions=instructionsOf(plugin,snapshot);
  if(instructions?.error) return status('unknown','Check instructions','warn');
  if(targets.some(t=>instructions?.stale_harnesses.includes(t.harness))) return status('prepare','Adapt again','warn');
  if(targets.some(t=>!readable(t,snapshot))) return status('unknown','Needs checking','warn');
  if(targets.some(t=>!distributionFor(plugin,t))) return status('prepare','Not available on every harness','accent');
  const installations=targets.map(t=>({target:t,installed:installedOn(plugin,t,snapshot)}));
  if(installations.some(i=>!i.installed)) return status('missing','Not installed yet','accent');
  if(installations.some(i=>i.installed?.version!==distributionFor(plugin,i.target)?.version)) return status('update','Update available','warn');
  return status('ok','Up to date','ok');
}
/** `unavailable`: the plugin has no version for the harness of the target (its source ships none and nothing was adapted), so there is nothing to install there; `reason`, when the plan
 * says it, is why. `adapt-again`: its build for that harness was made without the custom instructions it has now (`from`: 'never' when no build of it was adapted by Muro). `blocked`: the current
 * plan holds it back, with the service's reason. `disabled`: installed and turned off in the harness. */
export type CellKind = 'ok'|'install'|'update'|'replace'|'reinstall'|'activate'|'remove'|'unavailable'|'adapt-again'|'blocked'|'disabled'|'source-error'|'changes'|'unscanned'|'unknown'|'paused'|'none';
export interface CellStatus { kind:CellKind; from?:string; to?:string; reason?:string; count?:number }
const cell=(kind:CellKind,from?:string,to?:string):CellStatus=>({kind,...(from?{from}:{}),...(to?{to}:{})});
/** The operation kinds the service plans: each one is a change waiting to be applied. */
export const CHANGES=new Set<string>(['install','update','reinstall','activate','remove','remove-marketplace']);
/** One plugin on one target: the operation of a current plan for that pair, otherwise what the snapshot shows. A removal is only ever read from a plan, because a harness with a blocker gets none. */
export function cellState(plugin:Plugin,target:Target,snapshot:Snapshot,plan:Plan|null):CellStatus {
  if(!target.enabled) return cell('paused');
  const wantedHere = plugin.targets.includes(target.id);
  if(wantedHere && plugin.project_source_error) return {kind:'source-error',reason:plugin.project_source_error};
  const operations=currentPlan(snapshot,plan)?.operations.filter(o=>o.target_id===target.id&&o.plugin_id===plugin.id);
  if(operations && operations.length > 1) return {kind:'changes',count:operations.length};
  const op=operations?.[0];
  if(op?.replaces_existing) return cell('replace',op.from_version,op.to_version);
  if(op) return CHANGES.has(op.kind)?cell(op.kind as CellKind,op.from_version,op.to_version):cell('unknown');
  if(!wantedHere) return cell('none');
  const instructions=instructionsOf(plugin,snapshot);
  if(instructions?.error) return cell('unknown');
  const wanted=distributionFor(plugin,target);
  if(instructions?.stale_harnesses.includes(target.harness)) return {kind:'adapt-again',...(wanted?.origin==='muro'?{}:{from:'never'})};
  // What the current plan holds back: never read as what the snapshot shows.
  const held=currentPlan(snapshot,plan)?.blocked?.find(b=>b.target_id===target.id&&b.plugin_id===plugin.id);
  if(!wanted) return held?{kind:'unavailable',reason:held.reason}:cell('unavailable');
  if(held) return {kind:'blocked',reason:held.reason};
  const inventory = snapshot.inventory.find(i => i.target_id === target.id);
  if(inventory?.unscanned) return cell('unscanned');
  if(!inventory?.complete || !inventory.supported) return cell('unknown');
  const installed=installedOn(plugin,target,snapshot);
  if(!installed) return cell('install',undefined,wanted.version);
  // A record whose files are gone is put back (the service plans an update); one turned off in the harness is not in sync, and only a check says whether Muro turns it on again.
  if(installed.present===false) return {kind:'update',from:installed.version,to:wanted.version,reason:'Files missing'};
  if(installed.version!==wanted.version) return cell('update',installed.version,wanted.version);
  return installed.enabled===false?cell('disabled',installed.version,wanted.version):cell('ok',installed.version,wanted.version);
}
export interface HarnessStatus { kind:'paused'|'unscanned'|'unknown'|'changes'|'blocked'|'adapt-again'|'unavailable'|'disabled'|'source-error'|'unseen'|'not-checked'|'ok'; count:number }
/** The state line of a harness column. A harness that cannot be read is never in sync; the count is of what the kind names. `unseen`: the record says changes are waiting and this column has none of its own to show (the record does not say where they are), so it cannot say it is in sync: `count` is the recorded total. */
export function harnessState(target:Target,snapshot:Snapshot,plan:Plan|null):HarnessStatus {
  if(!target.enabled) return {kind:'paused',count:0};
  const inventory = snapshot.inventory.find(i => i.target_id === target.id);
  if(inventory?.unscanned) return {kind:'unscanned',count:0};
  if(!inventory?.complete || !inventory.supported) return {kind:'unknown',count:0};
  const kinds=snapshot.registry.plugins.map(p=>cellState(p,target,snapshot,plan).kind);
  const count=(wanted:(k:CellKind)=>boolean)=>kinds.filter(wanted).length;
  const checked=currentPlan(snapshot,plan);
  // A Hermes package can have two native operations in one cell. Removals outside the list have no cell.
  const changes=checked ? checked.operations.filter(o=>o.target_id===target.id).length : count(k=>CHANGES.has(k));
  const held=count(k=>k==='blocked'),adapt=count(k=>k==='adapt-again'),unavailable=count(k=>k==='unavailable'),off=count(k=>k==='disabled'),unreadable=count(k=>k==='unknown'),failed=count(k=>k==='source-error');
  const record=checked?null:recorded(snapshot),unseen=record?.pending??0;
  // In sync only as far as a check of this revision knows: with neither a plan nor a record of it, nothing current was checked.
  const fine:HarnessStatus=checked||record?{kind:'ok',count:0}:{kind:'not-checked',count:0};
  return changes?{kind:'changes',count:changes}:failed?{kind:'source-error',count:failed}:held?{kind:'blocked',count:held}:adapt?{kind:'adapt-again',count:adapt}:unavailable?{kind:'unavailable',count:unavailable}:unreadable?{kind:'unknown',count:unreadable}:unseen?{kind:'unseen',count:unseen}:off?{kind:'disabled',count:off}:fine;
}
/** `errors` is the sources the last check could not resolve; `projects` the plugins whose project file or update policy needs attention (`project_source_error`), which no source answer fixes. */
/** The changes of the current plan on a harness that no row of the table shows: the removals of plugins outside the list and the broken marketplaces. They are counted where they are seen (the section of what is installed outside the list, the warnings), not as the column's own. */
export function outsideList(snapshot:Snapshot,plan:Plan|null,target:Target):number {
 const listed=new Set(snapshot.registry.plugins.map(p=>p.id));
 return currentPlan(snapshot,plan)?.operations.filter(o=>o.target_id===target.id&&!listed.has(o.plugin_id)).length??0;
}
export interface SyncSummary { kind:'no-harness'|'not-checked'|'changed'|'installed'|'changes'|'blocked'|'ok'; operations:number; blockers:number; errors:number; projects:number; byKind:Record<string,number> }
/** The strip over the table. The counts are those of the plan while it is of the snapshot's revision; with none, those the service recorded for this revision, with no breakdown by kind (`byKind` is empty); with neither, nothing was checked (`not-checked`), or the last check was of an earlier revision: the list changed since (`changed`). `errors` is the sources the last check could not resolve. */
export function syncSummary(snapshot:Snapshot,plan:Plan|null):SyncSummary {
  const empty=(kind:SyncSummary['kind']):SyncSummary=>({kind,operations:0,blockers:0,errors:0,projects:0,byKind:{}});
  if(!snapshot.registry.targets.some(t=>t.enabled)) return empty('no-harness');
  const checked=currentPlan(snapshot,plan),record=checked?null:recorded(snapshot);
  if(!checked&&!record) return empty(snapshot.sync.last_check&&snapshot.sync.revision!==snapshot.registry.revision?(snapshot.sync.installed_since?'installed':'changed'):'not-checked');
  const byKind:Record<string,number>={};
  for(const o of checked?.operations??[]) {
    const kind=o.replaces_existing?'replace':o.kind;
    byKind[kind]=(byKind[kind]||0)+1;
  }
  const archivedErrors=snapshot.registry.plugins.filter(p=>p.project_source_error && snapshot.registry.targets.some(t=>t.enabled&&p.targets.includes(t.id))).length;
  const operations=checked?checked.operations.length:record!.pending!,blockers=checked?checked.blockers.length:record!.blockers??0,errors=snapshot.sync.errors??0;
  return {kind:operations?'changes':blockers?'blocked':'ok',operations,blockers,errors,projects:archivedErrors,byKind};
}
export interface SyncHeadline { kind:SyncSummary['kind']|'unreadable'|'sources'|'projects'; operations:number; blockers:number; errors:number; projects:number; byKind:Record<string,number>; unreadable:{target:Target;count:number}[] }
/** What the strip leads with. A harness column that cannot be read (its inventory, or the instructions of one of its plugins; `count` tells which) never reads as in sync, and neither does a source that could not be resolved: with nothing to apply they replace "ok" and "blocked", the unreadable harness first. */
export function syncHeadline(snapshot:Snapshot,plan:Plan|null):SyncHeadline {
  const summary=syncSummary(snapshot,plan);
  const unreadable=snapshot.registry.targets.filter(t=>t.enabled).map(target=>({target,state:harnessState(target,snapshot,plan)})).filter(x=>x.state.kind==='unknown').map(x=>({target:x.target,count:x.state.count}));
  const quiet=summary.kind==='ok'||summary.kind==='blocked';
  const unchecked = snapshot.inventory.some(i => i.unscanned && snapshot.registry.targets.some(t => t.enabled && t.id === i.target_id));
  return {...summary,kind:quiet&&unreadable.length?'unreadable':quiet&&summary.errors?'sources':quiet&&summary.projects?'projects':summary.kind==='ok'&&unchecked?'not-checked':summary.kind,unreadable};
}
/** What an enabled harness holds that it cannot load itself (the `warnings` of its inventory), each with its harness. The service read around it: the harness is listed and managed all the same, so this is told beside the sync state and never takes its place. */
export function harnessWarnings(snapshot:Snapshot):{target:Target;message:string}[] {
  return snapshot.registry.targets.filter(t=>t.enabled).flatMap(target=>(snapshot.inventory.find(i=>i.target_id===target.id)?.warnings??[]).map(message=>({target,message})));
}
/** Whether two plans ask for the same operations on the same builds, in any order. */
export function sameOperations(a:Plan|null,b:Plan|null):boolean {
  if(!a||!b||a.operations.length!==b.operations.length) return false;
  const key=(o:Operation)=>JSON.stringify([o.target_id,o.plugin_id,o.name,o.kind,o.from_version,o.to_version,o.artifact?.digest,o.previous_id,o.replaces_existing===true]),left=a.operations.map(key).sort(),right=b.operations.map(key).sort();
  return left.every((k,i)=>k===right[i]);
}
/** Whether an operation uninstalls plugins: a `remove`, or a broken marketplace that takes plugins with it (the service's `uninstalls`). It waits for the person's confirmation. */
export const uninstalls=(o:Operation):boolean=>o.kind==='remove'||(o.kind==='remove-marketplace'&&!!o.plugins?.length);
export const replacementCount=(plan:Plan):number=>plan.operations.filter(o=>o.replaces_existing).length;
/** What a plan removes: `total` is its operations that uninstall (the number `confirm_removals` names); `missing` of them clear a record whose files are gone (`present === false`: an operation without the field is a real uninstall), `uninstall` is the plugins the others take away (a broken marketplace takes all of its own). */
export function removals(plan:Plan):{total:number;uninstall:number;missing:number} {
 const gone=plan.operations.filter(uninstalls),missing=gone.filter(o=>o.kind==='remove'&&o.present===false).length;
 const uninstall=gone.filter(o=>!(o.kind==='remove'&&o.present===false)).reduce((n,o)=>n+(o.kind==='remove-marketplace'?o.plugins?.length??0:1),0);
 return {total:gone.length,uninstall,missing};
}
/** The primary button of the review sheet. With removals it says what they do (uninstall, clear a record without files, or both), so confirming is reading; without any it is the plain count of changes. */
export function removalLabel(plan:Plan):string {
 const {total,uninstall,missing}=removals(plan);
 if(!total) return `Apply ${plural(plan.operations.length,'change')}`;
 return uninstall&&missing?`Apply, uninstall ${uninstall} and clear ${missing} without files`:missing?`Apply and clear ${plural(missing,'record')} without files`:`Apply and uninstall ${plural(uninstall,'plugin')}`;
}
/** The reviewed plan carries the exact counts of operations the person confirmed or chose to skip. */
export function applyPayload(plan:Plan,choice:'confirm'|'skip'):Record<string,unknown> {
 const {total}=removals(plan);
 const replacements=replacementCount(plan);
 return {
   plan_id:plan.id,
   ...(plan.blockers.length?{allow_blocked:true}:{}),
   ...(total?(choice==='skip'?{skip_removals:true}:{confirm_removals:total}):{}),
   ...(replacements?(choice==='skip'?{skip_replacements:true}:{confirm_replacements:replacements}):{}),
 };
}
/** What the notice says after an apply: the changes it applied, and the removals it left out (`skipped`, from the service's answer). */
export const appliedNotice=(applied:number,skipped=0):string=>`${plural(applied,'change')} applied.${skipped?` ${plural(skipped,'removal')} left out.`:''}`;
/** Whether Apply all must open the review sheet instead of applying: a fresh plan that has blockers, nothing to do, a removal or a broken marketplace to take out of a harness (the sheet names what goes with it), or is not what was shown, was not seen as it is. A removal is never applied without the person's confirmation in the sheet. */
export const mustReview=(shown:Plan|null,fresh:Plan):boolean=>!!fresh.blockers.length||!fresh.operations.length||removals(fresh).total>0||fresh.operations.some(o=>o.kind==='remove-marketplace'||o.replaces_existing)||!sameOperations(shown,fresh);
/** The current plan places the replacement action next to the desired plugin. */
export const replacementFor=(plan:Plan|null,targetId:string,nativeId:string):Operation|undefined=>
  plan?.operations.find(o=>o.replaces_existing&&o.target_id===targetId&&o.previous_id===nativeId);
/** The installed copy with a pending replacement can be reviewed from its managed row in Sync. */
export function unlisted(snapshot:Snapshot,plan:Plan|null=null):{target:Target;plugin:InstalledPlugin;index:number}[] {
  const checked=currentPlan(snapshot,plan);
  return snapshot.registry.targets.filter(t=>t.enabled).flatMap(target=>{
    const inventory=snapshot.inventory.find(i=>i.target_id===target.id);
    if(!inventory?.complete) return [];
    return inventory.plugins.map((plugin,index)=>({target,plugin,index})).filter(({plugin})=>
      !plugin.removal_protected&&!inList(snapshot,target,plugin)
      &&!replacementFor(checked,target.id,plugin.id));
  });
}
/** What "Uninstall, asking first" does to one plugin outside the list, as far as a plan of this revision says: `planned` when the plan removes it (it waits for the review sheet's confirmation),
 * `held` when the plan removes nothing on that harness because something there is not ready (a harness with a blocker gets no removal), `unchecked` with no plan of this revision. */
export function removalOf(snapshot:Snapshot,plan:Plan|null,target:Target,installed:InstalledPlugin):'planned'|'held'|'unchecked' {
 const current=currentPlan(snapshot,plan);
 if(!current) return 'unchecked';
 if(current.operations.some(o=>o.target_id===target.id&&(o.kind==='remove'&&o.native_id===installed.id||o.kind==='remove-marketplace'&&!!o.plugins?.includes(installed.id)))) return 'planned';
 return current.blockers.some(b=>b.startsWith(`${target.name}:`)||b.startsWith(`${target.name} / `))||current.blocked?.some(b=>b.target_id===target.id)?'held':'unchecked';
}
export const exclusiveMode=(targets:Target[]):'keep'|'remove'|'mixed'=>targets.length&&targets.every(t=>t.exclusive)?'remove':targets.some(t=>t.exclusive)?'mixed':'keep';
/** A time the service recorded (epoch seconds as text) in the words of the interface. */
export function stamp(value:string|null,now=new Date()):string {
  if(!value) return 'never';
  if(!/^\d+$/.test(value)) return value;
  const at=new Date(Number(value)*1000),day=(d:Date)=>new Date(d.getFullYear(),d.getMonth(),d.getDate()).getTime(),diff=Math.round((day(now)-day(at))/864e5),time=at.toLocaleTimeString('en-GB',{hour:'2-digit',minute:'2-digit'});
  return diff===0?`today ${time}`:diff===1?`yesterday ${time}`:diff===-1?`tomorrow ${time}`:`${at.toLocaleDateString('en-GB',{day:'numeric',month:'short'})} ${time}`;
}
/** `action` keeps the plugins with a cell still to act on (anything but in sync or not here); any other filter is a plugin state kind. */
const needsAction=(p:Plugin,s:Snapshot,plan:Plan|null)=>s.registry.targets.some(t=>t.enabled&&!['ok','none'].includes(cellState(p,t,s,plan).kind));
export function filterPlugins(plugins:Plugin[],query:string,filter:string,snapshot:Snapshot,plan:Plan|null=null):Plugin[] {return plugins.filter(p=>(p.name+' '+p.source).toLocaleLowerCase().includes(query.toLocaleLowerCase())&&(filter==='all'||(filter==='action'?needsAction(p,snapshot,plan):filter===pluginState(p,snapshot).kind)));}
/** What a plugin's row says for its version. A release or a pin is its version; the latest commit (`HEAD`) and a folder on this computer (`local`) have none, so the versions their builds declare stand in, and `commit` is the commit when the version is not it. */
export function versionOf(p:Plugin):{version:string;commit:string} {
 const resolved=p.upstream_version||'';
 if(resolved!=='HEAD'&&resolved!=='local')return {version:resolved,commit:''};
 const builds=[...new Set(p.distributions.map(d=>d.version).filter(Boolean))].join(', ');
 const commit=resolved==='HEAD'&&p.upstream_revision?`@${p.upstream_revision.slice(0,7)}`:'';
 return builds?{version:builds,commit}:{version:commit||resolved,commit:''};
}
/** The harnesses Muro builds a plugin for: every build of a project has one for each including DeepSeek profile bundles. */
export const MURO_HARNESSES = ['claude-code', 'codex', 'opencode', 'pi', 'hermes', 'antigravity', 'deepseek'] as const;
/** A plugin from a Muro project whose file holds no build for `harness`, one Muro builds: an earlier Muro made the file, and a rebuild makes it. */
export function notBuilt(plugin: Plugin, harness: string): boolean {
  return !!plugin.resolved_project && !plugin.project_source_error && (MURO_HARNESSES as readonly string[]).includes(harness)
    && !plugin.distributions.some(d => d.harness === harness && d.path);
}
export const harnessNames:Record<string,string>={'claude-code':'Claude Code',codex:'Codex',opencode:'OpenCode',pi:'Pi',hermes:'Hermes',antigravity:'Antigravity CLI','antigravity-ide':'Antigravity IDE','vscode-copilot':'VS Code Copilot',deepseek:'DeepSeek'};
export const harnessInitials:Record<string,string>={'claude-code':'CC',codex:'CX',opencode:'OC',pi:'PI',hermes:'HM',antigravity:'AG','antigravity-ide':'AI','vscode-copilot':'VC',deepseek:'DS'};
// Readers of data the page did not write (a project file from elsewhere, a service older than the window): a field of the wrong type is left out, never guessed.
export const obj=(v:unknown):Record<string,unknown>|null=>v&&typeof v==='object'&&!Array.isArray(v)?v as Record<string,unknown>:null;
export const text=(v:unknown,fallback=''):string=>typeof v==='string'?v:fallback;
export const amount=(v:unknown):number|null=>typeof v==='number'&&Number.isFinite(v)&&v>=0?v:null;
/** The AI engine as the pages say it: what answers a free-text simulation (a coding agent or an API) and an AI adaptation (a coding agent today). */
export interface Engine {api:boolean;harness:string;harnessModel:string;budget:number|null;model:string;base:string}
/** `registry.settings.ai` of the snapshot. A service that has none yet has its agent: the old `agent` setting is the harness. The one reading of the engine, for the simulator and for the Adapt with AI dialog. */
export function engineOf(settings:unknown):Engine {
 const s=obj(settings)??{},ai=obj(s.ai)??{};
 return {api:ai.engine==='api',harness:text(ai.harness)||text(s.agent)||'claude-code',harnessModel:text(ai.harness_model).trim(),budget:amount(ai.budget_usd),model:text(ai.model).trim(),base:text(ai.api_base).trim()};
}
/** The model an AI run starts with, as the dialog that starts it says it. Without one the agent picks its own, and Muro cannot say which before it runs. */
export const modelLine=(e:Engine):string=>e.harnessModel?`Model: ${e.harnessModel}. It is chosen in Settings → AI.`:`No model is chosen in Settings → AI: ${harnessNames[e.harness]??e.harness} picks one.`;
/** What an installed plugin becomes in the list: its own folder is the source and its one build, kept at the version it has. A plugin that reports no version cannot be pinned, so it follows the stable policy; the id is new. */
export const listedPlugin=(installed:InstalledPlugin,target:Target):Plugin=>({id:crypto.randomUUID(),name:installed.name,source:installed.path,policy:installed.version?'pinned':'stable',pinned_version:installed.version,targets:[target.id],distributions:[{harness:target.harness,path:installed.path,version:installed.version}]});
/** What "Add to my list" and the first run save for an installed plugin: the plugin, and the installation it takes over (`adopt`), which the service binds to the plugin, so the next sync finds it installed instead of installing a second copy beside it. */
export const listing=(installed:InstalledPlugin,target:Target,revision:number)=>({revision,plugin:listedPlugin(installed,target),adopt:{target_id:target.id,native_id:installed.id}});
/** Whether the list already holds this installed plugin: Muro put it there, or a plugin of the list targets the harness with a build in the folder it is installed in. */
export const inList=(snapshot:Snapshot,target:Target,installed:InstalledPlugin):boolean=>installed.managed||(!!installed.path&&snapshot.registry.plugins.some(p=>p.targets.includes(target.id)&&p.distributions.some(d=>d.harness===target.harness&&d.path===installed.path)));
/** What a line of an inventory adds for an entry whose files are gone (`present === false`): its record is still there, its folder is not. */
export const filesMissing=(installed:InstalledPlugin):string=>installed.present===false?' · files missing':'';
/** The granular automatic-sync categories, with backward-compatible defaults for older registries. */
export interface AutoSyncPolicy { installUpdate:boolean; restore:boolean; removeUnlisted:boolean }
export function autoSyncPolicy(settings:Partial<Snapshot['registry']['settings']>|null|undefined):AutoSyncPolicy {
 return { installUpdate: settings?.auto_install_update !== false, restore: settings?.auto_restore !== false, removeUnlisted: settings?.auto_remove_unlisted === true };
}
/** Coding agents the AI settings can name (the registry's `ai::HARNESSES`). Each task says what it takes: a project run Claude Code, Hermes Agent or OpenCode, a simulation Claude Code or Codex, an adaptation Claude Code. */
export const AI_HARNESSES = ['claude-code', 'codex', 'hermes', 'opencode'] as const;
export const isAiHarness = (harness:string):boolean => (AI_HARNESSES as readonly string[]).includes(harness);
/** Dynamic coding-agent options built from the user's configured harnesses: AI-capable harnesses are selectable (always keeping Claude Code and the saved agent reachable so project runs remain possible), and sync-only harnesses appear in a labeled secondary group. */
export function configuredAiAgents(targets:readonly Target[], current:string):{ options:{value:string;label:string}[]; syncOnly:{value:string;label:string;name:string}[] } {
 const seen = new Set<string>(), options:{value:string;label:string}[] = [], syncOnly:{value:string;label:string;name:string}[] = [];
 for (const t of targets) {
  if (seen.has(t.harness)) continue;
  seen.add(t.harness);
  const label = harnessNames[t.harness] ?? t.name ?? t.harness;
  if (isAiHarness(t.harness)) options.push({ value: t.harness, label });
  else syncOnly.push({ value: `unsupported:${t.harness}`, label: `${label} — sync only`, name: label });
 }
 for (const required of [current, 'claude-code']) {
  if (required && isAiHarness(required) && !seen.has(required)) {
   seen.add(required);
   options.unshift({ value: required, label: harnessNames[required] ?? required });
  }
 }
 return { options, syncOnly };
}
/** Whether a continuous realtime scan is active, or null when off. */
export const nextCheck=(snapshot:Snapshot):string|null=>{const settings=snapshot.registry.settings;return !settings.auto_sync?null:autoSyncPolicy(settings).removeUnlisted?'continuous (auto-delete on)':'continuous';};

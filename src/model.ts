export interface Project {
  id:number; name:string; path:string; description:string; tags:string
  favorite:boolean; archived:boolean; authorized:boolean; accessed:number|null; git_checked?:number|null; git_changed?:boolean|null
}
export interface Plan {
  category:string; milestone:string; in_progress:boolean; next:boolean
  checklist:{label:string; done:boolean}[]
}
export interface Item {
  id:number|null; project:number; task:boolean; title:string; body:string
  priority:number; done:boolean; due:string; tags:string; archived:boolean; planner?:Plan
}
export interface Activity { label:string; time:number; kind:'action'|'observation'; project:number|null }
export interface Catalog {
  projects:Project[]; items:Item[]; theme:'light'|'dark'|'auto'; activity:Activity[]
}
export interface Evidence { category:string; source:string; detail:string }
export interface Requirement { tool:string; source:string; value:string }
export interface Stack { evidence:Evidence[]; requirements:Requirement[]; technologies:[string,string][]; scripts:string[]; warnings:string[] }
export interface GitStatus { changes:{path:string; staged:string|null; working:string|null}[]; limits:string[]; }
export interface Git { branch:string|null; detached:boolean; head:string|null; branches:string[]; remote_refs:[string,string][]; refs_limited:boolean; unborn:boolean; status:GitStatus; history_limited:boolean; commits:{ oid:string; author:string; time:number|null; subject:string }[] }
export interface Entry {name:string; directory:boolean; hidden:boolean; ignored?:boolean|null; size:number}
export interface Tool {name:string; path:string|null; version:string|null; error:string|null; checked:number; installation:string}
export interface Candidate {key:number; path:string}
export function filterProjects(projects:Project[],query:string,scope:string,order:string) {
  const search = query.trim().toLocaleLowerCase('pt-BR')
  return projects.filter(p => (scope === 'archived' ? p.archived : !p.archived) &&
    (scope !== 'favorites' || p.favorite) &&
    [p.name,p.path,p.tags,p.description].some(text => text.toLocaleLowerCase('pt-BR').includes(search)))
    .sort((a,b) => order === 'recent' ? (b.accessed ?? 0)-(a.accessed ?? 0) :
      (order === 'favorite' ? Number(b.favorite)-Number(a.favorite) : 0) || a.name.localeCompare(b.name,'pt-BR'))
}
export function quoteShell(path:string) { return "'" + path.replaceAll("'", "'\\''") + "'" }
export function emptyItem(project:number,task:boolean):Item {
  return {id:null,project,task,title:'',body:'',priority:1,done:false,due:'',tags:'',archived:false,planner:{category:'',milestone:'',in_progress:false,next:false,checklist:[]}}
}

export function requirementStatus(requirement:Requirement, inventory:Tool[]|null) {
  if (!inventory) return 'Ambiente ainda não consultado'
  const tool = inventory.find(entry => entry.name === requirement.tool)
  if (!tool?.path) return 'Ferramenta indisponível no escopo consultado'
  if (!tool.version) return 'Ferramenta detectada · versão desconhecida'
  const exact = /^v?(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/
  const requested = exact.test(requirement.value) ? requirement.value.replace(/^v/, '') : null
  const installed = exact.test(tool.version) ? tool.version.replace(/^v/, '') : null
  if (!['Node.js','npm'].includes(tool.name) || !requested || !installed) return 'Compatibilidade inconclusiva'
  return requested === installed ? 'Versão exata atendida' : 'Versão exata diferente'
}

export interface Project {
  id:number; name:string; path:string; description:string; tags:string
  favorite:boolean; archived:boolean; authorized:boolean; accessed:number|null; git_checked?:number|null; git_changed?:boolean|null
}
export interface Item {
  id:number|null; project:number; task:boolean; title:string; body:string
  priority:number; done:boolean; due:string; tags:string; archived:boolean
}
export interface Catalog {
  projects:Project[]; items:Item[]; theme:'light'|'dark'|'auto'; activity:[string,number][]
}
export interface Stack { technologies:[string,string][]; scripts:string[]; warnings:string[] }
export interface GitStatus { changes:{path:string; staged:string|null; working:string|null}[]; limits:string[]; }
export interface Git { branch:string|null; detached:boolean; head:string|null; branches:string[]; unborn:boolean; status:GitStatus; history_limited:boolean; commits:{ oid:string; author:string; time:number|null; subject:string }[] }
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
  return {id:null,project,task,title:'',body:'',priority:1,done:false,due:'',tags:'',archived:false}
}

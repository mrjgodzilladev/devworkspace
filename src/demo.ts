import type { Catalog, Item, Project } from './model'
const initial:Catalog = {
  theme:'auto',
  projects:[
    {id:1,name:'Atlas de componentes',path:'/demo/atlas',description:'Biblioteca de componentes da equipe de produto.',tags:'Design, Svelte',favorite:true,archived:false,authorized:true,accessed:1796310000,git_checked:Math.floor(Date.now()/1000),git_changed:true},
    {id:2,name:'Maré API',path:'/demo/mare-api',description:'Serviço de ingestão de leituras oceanográficas.',tags:'Go, API',favorite:true,archived:false,authorized:true,accessed:1796223600},
    {id:3,name:'Caderno Orbital',path:'/demo/caderno',description:'Ferramentas para análise de órbitas.',tags:'Python, Pesquisa',favorite:false,archived:false,authorized:false,accessed:null},
    {id:4,name:'Quartzo CLI',path:'/demo/quartzo',description:'CLI para organizar coleções locais.',tags:'Rust, CLI',favorite:false,archived:false,authorized:true,accessed:1796137200},
  ],
  items:[
    {id:1,project:1,task:true,title:'Revisar contraste dos componentes',body:'Verificar textos secundários no tema claro.',priority:2,done:false,due:'',tags:'Design',archived:false},
    {id:2,project:2,task:true,title:'Atualizar exemplos da API',body:'',priority:1,done:false,due:'',tags:'Docs',archived:false},
    {id:3,project:1,task:false,title:'Convenções de componentes',body:'Preferir tokens compartilhados e foco visível.',priority:1,done:false,due:'',tags:'Design',archived:false},
  ],
  activity:[{label:'Diretório autorizado',time:1796310000,kind:'action',project:1},{label:'Diretório autorizado',time:1796223600,kind:'action',project:2}]
}
const data = structuredClone(initial)
const details = {
  1: { technologies:[['Runtime','Node.js'],['Framework','Svelte'],['Linguagem','TypeScript']],scripts:['npm run check','npm run build'],warnings:[] },
  2: { technologies:[['Linguagem','Go']],scripts:['go build ./...'],warnings:[] },
  4: { technologies:[['Linguagem','Rust']],scripts:['cargo build'],warnings:[] },
}
export async function demoInvoke(command:string,args:Record<string,unknown>):Promise<unknown> {
  const id = Number(args.id)
  if (command === 'catalog') return structuredClone(data)
  if (command === 'theme') { data.theme = args.value as Catalog['theme']; return }
  if (command === 'availability') return []
  if (command === 'cancel') return
  if (command === 'clear_history') {
    data.activity=[]
    for (const project of data.projects) {
      project.accessed=null; project.git_checked=null; project.git_changed=null
    }
    return
  }
  if (command === 'tools') return [
    {name:'Node.js',path:'/usr/bin/node',version:'v24.0.0',error:null,checked:1796310000,installation:'pacman -S nodejs'},
    {name:'Git',path:'/usr/bin/git',version:'git version 2.56.1',error:null,checked:1796310000,installation:'pacman -S git'},
    {name:'Rust',path:'/usr/bin/rustc',version:'rustc 1.100.1',error:null,checked:1796310000,installation:'https://rustup.rs'},
    {name:'Docker',path:null,version:null,error:null,checked:1796310000,installation:'pacman -S docker'},
  ]
  if (command === 'save_item') {
    const item = structuredClone(args.item as Item)
    if (item.planner && (!item.task || item.done || item.archived)) {
      item.planner.next = false
      item.planner.in_progress = false
    }
    if (item.planner?.next) {
      for (const old of data.items) {
        if (old.project===item.project && old.planner) old.planner.next=false
      }
    }
    if (item.id) data.items = data.items.map(old => old.id === item.id ? item : old)
    else data.items.unshift({...item,id: Math.max(0,...data.items.map(e=>e.id ?? 0))+1})
    return
  }
  if (['backup','register','discover'].includes(command)) throw new Error('Disponível na janela desktop.')
  const p = data.projects.find(project => project.id === id)
  if (!p) throw new Error('Projeto inexistente')
  if (command === 'edit') { Object.assign(p,args.project as Project); return }
  if (command === 'remove') { data.projects = data.projects.filter(project => project.id !== id); data.items = data.items.filter(item => item.project !== id); data.activity = data.activity.filter(event=>event.project!==id); return }
  if (command === 'revoke') {
    if (p.authorized) data.activity.unshift({label:'Autorização revogada',kind:'action',time:Math.floor(Date.now()/1000),project:p.id})
    p.authorized=false; p.git_checked=null; p.git_changed=null
    return
  }
  if (!p.authorized) throw new Error('Projeto sem autorização')
  if (command === 'stack') return {
    ...(details[id as keyof typeof details] ?? {technologies:[],scripts:[],warnings:[]}),
    evidence: id===1 ? [{category:'Dependência declarada',source:'package.json',detail:'Svelte'}] : [],
    requirements: id===1 ? [{tool:'Node.js',source:'package.json · engines.node',value:'24.0.0'}] : [],
  }
  if (command === 'git') return id === 4 ? null : {branch:'main',detached:false,head:'29f3be2e6999fa61f40fb44130cbed677f9ec4bcc',remote_refs:[['origin/main','29f3be2e6999fa61f40fb44130cbed677f9ec4bcc']],refs_limited:false,branches:['main','docs'],unborn:false,status:{changes:id===1?[{path:'src/main.ts',staged:null,working:'Modificado'}]:[],limits:[]},history_limited:false,commits:[{oid:'29f3be2e6999fa61f40fb44130cbed677f9ec4bcc',author:'Equipe Atlas',time:1796310000,subject:'Documenta tokens de interface'}]}
  if (command === 'entries') return args.path === '.' ? [
    {name:'src',directory:true,size:0,hidden:false},{name:'README.md',directory:false,size:132,hidden:false}
  ] : args.path === 'src' ? [{name:'main.ts',directory:false,size:46,hidden:false}] : []
  if (command === 'search_files') return ['README.md','src/main.ts'].filter(path=>path.split('/').at(-1)?.toLowerCase().includes(String(args.query).toLowerCase())).map(path=>({path,entry:{name:path.split('/').at(-1),directory:false,size:46,hidden:false}}))
  if (command === 'preview' && ['src/main.ts','README.md'].includes(String(args.path))) {
    return args.path === 'README.md' ? '# Projeto de demonstração\n\nAmostra fictícia para explorar o DevWorkspace.' : "export const observatory = 'local-first'"
  }
  throw new Error('Caminho não permitido')
}

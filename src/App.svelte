<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { Aperture, LayoutDashboard, Folder, GitBranch, Files, Terminal, ListTodo, Settings, Plus, Search, PanelLeft, RefreshCw, Star, ArrowUpRight, ChevronRight, FileText, Clock3, X, CircleAlert, FolderOpen, Command, ShieldCheck, GitCommitHorizontal, Wrench } from '@lucide/svelte'
  import { api, native } from './api'
  import { emptyItem, filterProjects, quoteShell } from './model'
  import type { Catalog, Project, Item, Stack, Git, Entry, Tool, Candidate } from './model'

  const nav = [
    {id:'overview', label:'Visão geral',icon:LayoutDashboard},
    {id:'projects', label:'Projetos',icon:Folder},
    {id:'git', label:'Git Inspector',icon:GitBranch},
    {id:'files', label:'File Explorer',icon:Files},
    {id:'tools', label:'Toolchains',icon:Terminal},
    {id:'notes', label:'Notas e tarefas',icon:ListTodo},
    {id:'scripts', label:'Comandos',icon:Command},
    {id:'preferences', label:'Preferências',icon:Settings},
  ]
  let page = $state('overview')
  let catalog = $state<Catalog>({projects:[],items:[],theme:'auto',activity:[]})
  let selected = $state<number|null>(null)
  let project = $derived(catalog.projects.find(p=>p.id===selected))
  let shown = $derived(nav.find(p=>p.id===page) ?? nav[0])
  let query = $state('')
  let scope = $state('active')
  let order = $state('favorite')
  let projects = $derived(filterProjects(catalog.projects,query,scope,order))
  let active = $derived(catalog.projects.filter(p=>!p.archived))
  let favorite = $derived(active.filter(p=>p.favorite))
  let recent = $derived(active.filter(p=>p.accessed !== null).sort((a,b)=>(b.accessed ?? 0)-(a.accessed ?? 0)).slice(0,5))
  let pending = $derived(catalog.items.filter(i=>i.task && !i.done && !i.archived))
  let stack = $state<Stack|null>(null)
  let git = $state<Git|null|undefined>(undefined)
  let entries = $state<Entry[]>([])
  let directory = $state('.')
  let fileOffset = $state(0)
  let hits = $state<{path:string;entry:Entry}[]|null>(null)
  let unavailable = $state<number[]|null>(null)
  let text = $state<{path:string;body:string}|null>(null)
  let tools = $state<Tool[]|null>(null)
  let busy = $state(false)
  let message = $state('')
  let error = $state('')
  let collapsed = $state(false)
  let dialog:HTMLDialogElement
  let searchBox = $state<HTMLInputElement>()
  let modal = $state('')
  let command = $state('')
  let draft = $state<Project|null>(null)
  let item = $state<Item|null>(null)
  let showArchived = $state(false)
  let candidates = $state<Candidate[]>([])
  let chosen = $state<number[]>([])
  let request = 0

  const formatDate = (seconds:number) => new Intl.DateTimeFormat('pt-BR',{dateStyle:'short',timeStyle:'short'}).format(seconds*1000)
  function errorText(value:unknown) { return value instanceof Error ? value.message : String(value) }

  async function run(action:()=>Promise<void>) {
    if (busy) return
    busy=true; error=''; message=''
    try { await action() } catch (e) { error=errorText(e) } finally { busy=false }
  }
  async function catalogLoad() {
    catalog = await api<Catalog>('catalog')
    document.documentElement.dataset.theme = catalog.theme
    if (!catalog.projects.some(p=>p.id===selected)) selected = catalog.projects[0]?.id ?? null
  }
  async function refresh(target=page) {
    const seq=++request
    const id=selected
    try {
      if (target==='tools') {
        const result = await api<Tool[]>('tools')
        if(seq===request) tools=result
      } else if (id && ['projects','scripts'].includes(target)) {
        const result = await api<Stack>('stack',{id})
        if(seq===request) { stack=result; await catalogLoad() }
      } else if (id && target==='git') {
        const result=await api<Git|null>('git',{id})
        if(seq===request) {git=result;await catalogLoad()}
      } else if (id && target==='files') {
        const result=await api<Entry[]>('entries',{id,path:directory,offset:fileOffset})
        if(seq===request) entries=result
      } else if (target==='overview') {
        await catalogLoad()
        unavailable=await api<number[]>('availability')
      }
    } catch (e) { if(seq===request) throw e }
  }
  function navigate(target:string,p?:number) {
    if(busy) return
    if(p !== undefined) selected=p
    page=target; query=''; stack=null; git=undefined; directory='.'; fileOffset=0; entries=[]; text=null; hits=null
    if(target==='tools' && tools) { error=''; return }
    void run(()=>refresh(target))
  }
  onMount(()=>{ void run(()=>refresh('overview')) })

  function add(id?:number) {
    return run(async()=>{
      const newId=await api<number|null>('register',{id:id ?? null})
      if(newId===null) return
      await catalogLoad()
      selected=newId; page='projects'; stack=null; scope='active'; query=''
      await refresh()
    })
  }
  async function discover() {
    await run(async()=>{
      candidates=await api<Candidate[]>('discover')
      chosen=[]
      await openModal('import')
    })
  }
  function changeTheme(value:Catalog['theme']) {
    return run(async()=>{await api('theme',{value});await catalogLoad()})
  }
  async function openModal(name:string) {
    modal=name
    await tick()
    if(!dialog.open) dialog.showModal()
  }
  function closeModal() { dialog?.close(); modal='' }
  function openPalette() { command=''; void openModal('command') }
  function keyboard(e:KeyboardEvent) {
    if(e.key==='Escape' && busy && !dialog?.open) void api('cancel').catch(()=>{})
    if(e.ctrlKey && !e.altKey && !e.metaKey) {
      if(e.key.toLowerCase()==='k') { e.preventDefault(); if(dialog?.open) closeModal(); else openPalette(); return }
      if(e.target instanceof HTMLElement && (['INPUT','TEXTAREA','SELECT'].includes(e.target.tagName)||e.target.isContentEditable)) return
      if(e.key.toLowerCase()==='f') { e.preventDefault(); if(searchBox) searchBox.focus(); else if(!dialog?.open) openPalette() }
      if(e.key.toLowerCase()==='n') { e.preventDefault(); if(!dialog?.open) void add() }
      if(e.key.toLowerCase()==='r') { e.preventDefault(); if(!dialog?.open) void run(()=>refresh()) }
    }
  }
  function projectEdit() {
    if (!project) return
    draft={...project}
    void openModal('project')
  }
  function saveProject() {
    if(!draft) return
    const {id,name,description,tags,favorite,archived}=draft
    void run(async()=>{await api('edit',{id,project:{name,description,tags,favorite,archived}});await catalogLoad();closeModal()})
  }
  function editItem(value:Item) {item={...value};void openModal('item')}
  function saveItem() { if(item) void run(async()=>{await api('save_item',{item:$state.snapshot(item)});await catalogLoad();closeModal()}) }
  function fileOpen(entry:Entry) {
    if(!selected) return
    const path=directory==='.' ? entry.name : directory+'/'+entry.name
    if(entry.directory) goDirectory(path)
    else void run(async()=>{text=null;text={path,body:await api<string>('preview',{id:selected,path})}})
  }
  function goDirectory(path:string,offset=0) {
    void run(async()=>{
      const result=await api<Entry[]>('entries',{id:selected,path,offset})
      directory=path; fileOffset=offset; entries=result; text=null; query=''; hits=null
    })
  }
  function searchFiles() {
    void run(async()=>{hits=await api<{path:string;entry:Entry}[]>('search_files',{id:selected,query})})
  }
  function openHit(hit:{path:string;entry:Entry}) {
    if(hit.entry.directory) goDirectory(hit.path)
    else void run(async()=>{text=null;text={path:hit.path,body:await api<string>('preview',{id:selected,path:hit.path})}})
  }
  function copy(value:string) {
    void run(async()=>{
      await navigator.clipboard.writeText(value)
      message='Copiado para a área de transferência'
    })
  }
  function external(action:string) {
    if(!project) return
    if(action==='files') void run(()=>api('open_external',{id:selected,action}))
    else void openModal(action)
  }
  const filteredItems = $derived(catalog.items.filter(i=>(!selected || i.project===selected) && i.archived===showArchived &&
    [i.title,i.body,i.tags].some(v=>v.toLocaleLowerCase('pt-BR').includes(query.toLocaleLowerCase('pt-BR')))))
  const gitFresh = $derived(active.filter(p=>p.git_changed!=null && p.git_checked!=null && Date.now()/1000-p.git_checked<900))
  const gitOld = $derived(active.filter(p=>p.git_checked!=null && Date.now()/1000-p.git_checked>=900).length)
  const metrics = $derived([
    {label:'Projetos ativos',value:active.length,icon:Folder,action:'projects',hint:'No catálogo'},
    {label:'Favoritos',value:favorite.length,icon:Star,action:'favorites',hint:'Acesso rápido'},
    {label:'Alterações Git',value:gitFresh.length?gitFresh.filter(p=>p.git_changed).length:'—',icon:GitBranch,action:'git',hint:gitFresh.length?gitFresh.length+' de '+active.length+' verificados':gitOld?'Leitura desatualizada':'Ainda não verificado'},
    {label:'Tarefas pendentes',value:pending.length,icon:ListTodo,action:'notes',hint:'Em aberto'},
  ])
</script>

<svelte:window onkeydown={keyboard}/>
<div class:collapsed class="shell">
  <aside class="sidebar">
    <div class="brand"><span class="brand-mark"><Aperture size={23}/></span><div><strong>DevWorkspace</strong><small>Developer Observatory</small></div></div>
    <button class="global-search" onclick={openPalette}><Search size={16}/><span>Busca global</span><kbd>Ctrl K</kbd></button>
    <nav aria-label="Navegação principal">
      <p>WORKSPACE</p>
      {#each nav as link}
        <button title={link.label} class:current={page===link.id} aria-current={page===link.id?'page':undefined} onclick={()=>navigate(link.id)}><link.icon size={17}/><span>{link.label}</span></button>
      {/each}
    </nav>
    {#if favorite.length}
      <div class="side-favorites"><p>FAVORITOS</p>{#each favorite.slice(0,5) as p}<button title={p.name} onclick={()=>navigate('projects',p.id)}><Star size={14}/><span>{p.name}</span></button>{/each}</div>
    {/if}
    <footer class="sidebar-footer"><ShieldCheck size={16}/><span>{native?'Dados locais':'Demonstração'}</span><small>v0.1.0</small></footer>
  </aside>
  <div class="workspace">
    <header class="topbar">
      <button class="icon" aria-label="Alternar barra lateral" onclick={()=>collapsed=!collapsed}><PanelLeft size={18}/></button>
      <span class="crumb">Workspace <ChevronRight size={13}/> <strong>{shown.label}</strong></span>
      <div class="spacer"></div>
      {#if !native}<span class="demo">Dados fictícios</span>{/if}
      <button class="icon" aria-label="Atualizar informações" disabled={busy} onclick={()=>run(()=>refresh())}><RefreshCw size={17}/></button>
      <button class="primary" disabled={busy} onclick={()=>add()}><Plus size={17}/> Projeto</button>
    </header>
    <main aria-busy={busy}>
      <div class="heading"><div><p class="eyebrow"><span></span> AMBIENTE LOCAL</p><h1>{shown.label}</h1>
        {#if page==='overview'}<p>Seus projetos, ferramentas e próximos passos.</p>{/if}</div>
        {#if page==='projects'}<button disabled={busy} onclick={discover}><FolderOpen size={16}/> Importar pasta</button>{/if}
        {#if page==='tools'}<button disabled={busy} onclick={()=>run(()=>refresh())}><RefreshCw size={16}/> Verificar ferramentas</button>{/if}
      </div>
      {#if busy}<p class="state" role="status">Consultando o workspace…</p>{/if}
      {#if message}<p class="state" role="status">{message}</p>{/if}
      {#if error}<p class="state error" role="alert"><CircleAlert size={17}/>{error}</p>{/if}

      {#if page==='overview'}
        <div class="metrics" aria-label="Resumo do workspace">
          {#each metrics as metric}
            <button class="metric" onclick={()=>{navigate(metric.action==='favorites'?'projects':metric.action);if(metric.action==='favorites')scope='favorites'}}>
              <span class="metric-label"><metric.icon size={16}/>{metric.label}<ArrowUpRight class="arrow" size={14}/></span>
              <strong>{metric.value}</strong><small>{metric.hint}</small>
            </button>
          {/each}
        </div>
        <div class="dashboard">
          <section class="panel">
            <div class="panel-head"><div><h2>Projetos recentes</h2><small>Últimos diretórios inspecionados</small></div><button class="quiet" onclick={()=>{scope='active';navigate('projects')}}>Ver projetos <ArrowUpRight size={15}/></button></div>
            {#each recent as p}
              <button class="row project-row" onclick={()=>navigate('projects',p.id)}><span class="tile"><Folder size={19}/></span><span class="row-main"><strong>{p.name}</strong><code>{p.path}</code></span><span class="chip">{p.tags.split(',')[0] || 'Projeto'}</span><ChevronRight size={15}/></button>
            {:else}<p class="empty">Os projetos aparecem aqui após a primeira inspeção.</p>{/each}
          </section>
          <section class="panel">
            <div class="panel-head"><div><h2>Atividade local</h2><small>Histórico do aplicativo</small></div><Clock3 size={18}/></div>
            {#each catalog.activity.slice(0,5) as [label,time]}
              <div class="row"><span class="activity-dot"></span><span class="row-main"><strong>{label}</strong><small>{formatDate(time)}</small></span></div>
            {:else}<p class="empty">Nenhuma atividade registrada.</p>{/each}
          </section>
          <section class="panel">
            <div class="panel-head"><div><h2>Próximas tarefas</h2><small>{pending.length} em aberto</small></div><button class="quiet" onclick={()=>navigate('notes')}>Ver tarefas <ArrowUpRight size={15}/></button></div>
            {#each pending.slice(0,4) as task}
              <button class="row project-row" onclick={()=>{navigate('notes',task.project); editItem(task)}}><span class="tile"><ListTodo size={18}/></span><span class="row-main"><strong>{task.title}</strong><small>{catalog.projects.find(p=>p.id===task.project)?.name}</small></span><ChevronRight size={15}/></button>
            {:else}<p class="empty">Nenhuma tarefa aberta.</p>{/each}
          </section>
          <section class="panel">
            <div class="panel-head"><div><h2>Ambiente</h2><small>Verificações sob demanda</small></div><Wrench size={18}/></div>
            <div class="row"><span class="row-main"><strong>Ferramentas detectadas</strong><small>{tools===null?'Ainda não verificadas':tools.filter(t=>t.path).length+' disponíveis'}</small></span><button class="quiet" onclick={()=>navigate('tools')}>Consultar</button></div>
            <div class="row"><span class="row-main"><strong>Diretórios indisponíveis</strong><small>{unavailable===null?'Ainda não verificados':unavailable.length+' indisponíveis'} · {active.filter(p=>!p.authorized).length} com acesso revogado</small></span></div>
          </section>
        </div>
      {:else if page==='projects'}
        <div class="toolbar">
          <input bind:this={searchBox} bind:value={query} placeholder="Buscar projetos…" aria-label="Buscar projetos">
          <select bind:value={scope} aria-label="Filtrar projetos"><option value="active">Ativos</option><option value="favorites">Favoritos</option><option value="archived">Arquivados</option></select>
          <select bind:value={order} aria-label="Ordenar projetos"><option value="favorite">Favoritos primeiro</option><option value="name">Nome</option><option value="recent">Recentes</option></select>
        </div>
        <div class="split">
          <section class="panel" aria-label="Catálogo">
            {#each projects as p}
              <button class="row project-row" class:current={selected===p.id} disabled={busy} onclick={()=>navigate('projects',p.id)}><span class="tile"><Folder size={18}/></span><span class="row-main"><strong>{p.name}</strong><code>{p.path}</code></span>{#if p.favorite}<Star size={15}/>{/if}</button>
            {:else}<p class="empty">Nenhum projeto nesta lista.</p>{/each}
          </section>
          {#if project}
            <section class="panel details">
              <div class="panel-head"><div><h2>{project.name}</h2><code>{project.path}</code></div><button onclick={projectEdit}>Editar</button></div>
              <p>{project.description || 'Sem descrição'}</p>
              {#if project.tags}<div class="tags">{#each project.tags.split(',') as tag}<span class="chip">{tag.trim()}</span>{/each}</div>{/if}
              {#if !project.authorized}<p class="state error">Acesso revogado</p>{/if}
              <div class="actions"><button disabled={busy} onclick={()=>add(selected ?? undefined)}>Localizar novamente</button><button disabled={!project.authorized||busy} onclick={()=>navigate('git',project?.id)}>Git</button><button disabled={!project.authorized||busy} onclick={()=>navigate('files',project?.id)}>Arquivos</button></div>
              <h3>Tecnologias</h3>
              {#if stack}
                <div class="tags">{#each stack.technologies as [category,name]}<span class="chip">{category} · {name}</span>{:else}<small>Stack desconhecida</small>{/each}</div>
                {#each stack.warnings as warning}<p class="state error">{warning}</p>{/each}
                <h3>Comandos de desenvolvimento</h3>
                {#each stack.scripts as script}<div class="row"><code class="row-main">{script}</code><button class="quiet" onclick={()=>copy(script)}>Copiar</button></div>{:else}<small>Nenhum comando identificado.</small>{/each}
              {:else}<small>Sem dados de inspeção.</small>{/if}
              <h3>Ações externas</h3>
              <div class="actions"><button disabled={!project.authorized||busy} onclick={()=>external('files')}>Abrir pasta</button><button disabled={!project.authorized||busy} onclick={()=>external('editor')}>VSCode</button><button disabled={!project.authorized||busy} onclick={()=>external('terminal')}>Terminal</button><button onclick={()=>copy(project?.path ?? '')}>Copiar caminho</button><button disabled={!project.authorized} onclick={()=>openModal('codex')}>Copiar Codex</button></div>
              <div class="actions"><button disabled={!project.authorized||busy} onclick={()=>openModal('revoke')}>Revogar acesso</button><button class="danger" disabled={busy} onclick={()=>openModal('remove')}>Remover do catálogo</button></div>
            </section>
          {/if}
        </div>
      {:else if ['git','files','notes','scripts'].includes(page)}
        <div class="toolbar">
          <select value={selected ?? ''} aria-label="Projeto selecionado" disabled={busy} onchange={e=>navigate(page,Number(e.currentTarget.value))}><option value="" disabled>Selecione um projeto</option>{#each catalog.projects as p}<option value={p.id}>{p.name}</option>{/each}</select>
          {#if page!=='git'&&page!=='scripts'}<input bind:this={searchBox} bind:value={query} placeholder="Pesquisar…" aria-label="Pesquisa contextual">{/if}
          {#if page==='files'}<button disabled={!selected||!query.trim()||busy} onclick={searchFiles}>Buscar no projeto</button>{/if}
          {#if page==='notes'}<label class="check"><input type="checkbox" bind:checked={showArchived}> Arquivados</label>{#if selected}<button onclick={()=>editItem(emptyItem(selected!,false))}>Nova nota</button><button class="primary" onclick={()=>editItem(emptyItem(selected!,true))}>Nova tarefa</button>{/if}<button disabled={!filteredItems.length||busy} onclick={()=>copy(JSON.stringify(filteredItems,null,2))}>Copiar seleção em JSON</button>{/if}
        </div>
        {#if page==='scripts'}
          <section class="panel details"><h2>Comandos de desenvolvimento</h2>
              {#each stack?.scripts ?? [] as script}<div class="row"><code class="row-main">{script}</code><button class="quiet" onclick={()=>copy(script)}>Copiar</button></div>{:else}<p class="empty">Nenhum comando identificado para o projeto selecionado.</p>{/each}
          </section>
        {:else if page==='git'}
          <section class="panel details">
            <p class="state">Objetos Git em packfiles ficam fora da inspeção. O histórico e a comparação do staging podem ficar parciais.</p>
            <p class="state">A divergência upstream (ahead/behind) não é calculada. As referências locais podem estar desatualizadas.</p>
            {#if git}
              <div class="panel-head"><div><h2>{git.detached?'Detached HEAD':git.branch}</h2><small>{git.unborn?'Branch sem commits':'Referência local'}</small></div><GitBranch size={22}/></div>
              {#if git.head}<div class="row"><GitCommitHorizontal size={18}/><code>{git.head}</code></div>{/if}
              <h3>Branches locais</h3><div class="tags">{#each git.branches as branch}<span class="chip">{branch}</span>{:else}<small>Nenhuma branch com referência registrada.</small>{/each}</div>
              <h3>Commits locais</h3>
              {#each git.commits as commit}
                <div class="row"><GitCommitHorizontal size={17}/><span class="row-main"><strong>{commit.subject || 'Sem mensagem'}</strong><small>{commit.author}{commit.time===null?'':' · '+formatDate(commit.time)}</small></span><code>{commit.oid.slice(0,8)}</code></div>
              {:else}<small>Nenhum commit disponível para leitura.</small>{/each}
              {#if git.history_limited}<p class="state">A leitura deste histórico terminou antes de completar a consulta.</p>{/if}
              <h3>Alterações conhecidas</h3>
              {#each git.status.changes as change}
                <div class="row"><FileText size={17}/><code class="row-main">{change.path}</code>{#if change.staged}<span class="chip">Staging · {change.staged}</span>{/if}{#if change.working}<span class="chip">Pasta · {change.working}</span>{/if}</div>
              {:else}<small>Nenhuma alteração identificada dentro do escopo da inspeção.</small>{/each}
              {#each git.status.limits as limit}<p class="state">{limit}</p>{/each}
            {:else}<p class="empty">{git===null?'Nenhum repositório Git nesta raiz.':'Selecione um projeto autorizado para consultar referências locais.'}</p>{/if}
          </section>
        {:else if page==='files'}
          <div class="split">
            <section class="panel">
              <div class="panel-head"><button class="quiet" onclick={()=>goDirectory('.')} disabled={!selected||busy}>Raiz</button>{#each directory==='.'?[]:directory.split('/') as part,index}<ChevronRight size={14}/><button class="quiet" onclick={()=>goDirectory(directory.split('/').slice(0,index+1).join('/'))} disabled={busy}>{part}</button>{/each}</div>
              {#if hits !== null}
                <div class="row"><span class="row-main">Resultados no projeto</span><button onclick={()=>hits=null}>Limpar</button></div>
                {#each hits as hit}<button class="row project-row" disabled={busy} onclick={()=>openHit(hit)}><span class="row-main">{hit.path}</span><ChevronRight size={15}/></button>{:else}<p class="empty">Nenhuma correspondência dentro do limite de busca.</p>{/each}
              {:else}
              {#each entries.filter(e=>e.name.toLowerCase().includes(query.toLowerCase())) as entry}
                <button class="row project-row" disabled={busy} onclick={()=>fileOpen(entry)}>{#if entry.directory}<Folder size={17}/>{:else}<FileText size={17}/>{/if}<span class="row-main">{entry.name}</span>{#if entry.hidden}<span class="chip">Oculto</span>{/if}{#if entry.ignored}<span class="chip">Ignorado</span>{/if}{#if !entry.directory}<code>{entry.size} B</code>{/if}</button>
              {:else}<p class="empty">Nenhuma entrada disponível.</p>{/each}
              {#if fileOffset>0||entries.length===500}<div class="row"><button disabled={fileOffset===0||busy} onclick={()=>goDirectory(directory,fileOffset-500)}>Anterior</button><span class="row-main">Página {fileOffset/500+1}</span><button disabled={entries.length<500||fileOffset>=4500||busy} onclick={()=>goDirectory(directory,fileOffset+500)}>Próxima</button></div>{/if}{/if}
            </section>
            <section class="panel details" aria-label="Prévia de arquivo">{#if text}<h2>{text.path}</h2><pre>{text.body}</pre>{:else}<p class="empty">Selecione um arquivo textual para visualizar.</p>{/if}</section>
          </div>
        {:else}
          <section class="panel">
            {#each filteredItems as record}
              <button class="row project-row" onclick={()=>editItem(record)}>{#if record.task}<ListTodo size={18}/>{:else}<FileText size={18}/>{/if}<span class="row-main"><strong>{record.title}</strong><small>{record.body}</small></span><span class="chip">{record.task?(record.done?'Concluída':['Baixa','Normal','Alta'][record.priority]):'Nota'}</span>{#if record.due}<code>{record.due}</code>{/if}<ChevronRight size={15}/></button>
            {:else}<p class="empty">Nenhuma nota ou tarefa corresponde à seleção.</p>{/each}
          </section>
        {/if}
      {:else if page==='tools'}
        <div class="toolbar"><input bind:this={searchBox} bind:value={query} placeholder="Buscar ferramenta…" aria-label="Buscar ferramenta"></div>
        <section class="panel"><div class="panel-head"><h2>Ferramentas locais</h2><Terminal size={18}/></div>
          {#each (tools ?? []).filter(t=>t.name.toLowerCase().includes(query.toLowerCase())) as tool}
            <div class="row"><span class="tile"><Terminal size={17}/></span><span class="row-main"><strong>{tool.name}</strong><code>{tool.version ?? tool.error ?? tool.installation}</code>{#if tool.path}<small>{tool.path}</small>{/if}</span><small>{formatDate(tool.checked)}</small><span class="chip">{tool.error?'Erro':tool.path?'Detectada':'Ausente'}</span></div>
          {:else}<p class="empty">{tools?'Nenhuma ferramenta encontrada pela busca.':'Inicie uma verificação para consultar o ambiente.'}</p>{/each}
        </section>
      {:else if page==='preferences'}
        <section class="panel details"><h2>Aparência</h2><div class="actions">{#each [['auto','Sistema'],['light','Claro'],['dark','Escuro']] as [value,label]}<button class:current={catalog.theme===value} aria-pressed={catalog.theme===value} disabled={busy} onclick={()=>changeTheme(value as Catalog['theme'])}>{label}</button>{/each}</div>
          <h2>Dados locais</h2><p>O backup inclui o catálogo, as preferências, as notas e as tarefas.</p><button disabled={busy} onclick={()=>run(async()=>{await api('backup');message='Backup criado no diretório de dados'})}>Criar backup SQLite</button>
          <h2>Atalhos</h2><dl>{#each [['Ctrl K','Command palette'],['Ctrl F','Pesquisa contextual'],['Ctrl N','Adicionar projeto'],['Ctrl R','Atualizar seção'],['Esc','Fechar diálogo']] as [key,label]}<div><dt><kbd>{key}</kbd></dt><dd>{label}</dd></div>{/each}</dl>
        </section>
      {/if}
    </main>
    <footer class="statusbar"><span><span class="activity-dot"></span> {native?'Workspace local':'Demonstração no navegador'}</span><span>{active.length} projetos ativos · Linux</span></footer>
  </div>
</div>

<dialog bind:this={dialog} onclose={()=>modal=''} aria-label="Ações do workspace">
  <div class="panel-head"><h2>{modal==='command'?'Busca global':modal==='project'?'Editar projeto':modal==='item'?'Nota ou tarefa':modal==='import'?'Importar projetos':'Confirmar ação'}</h2><button class="icon" onclick={closeModal} aria-label="Fechar"><X size={19}/></button></div>
  {#if modal==='command'}
    <div class="dialog-body"><input type="search" bind:value={command} placeholder="Buscar páginas e projetos…" aria-label="Buscar páginas e projetos">
      {#each nav.filter(n=>n.label.toLowerCase().includes(command.toLowerCase())) as link}<button class="row project-row" onclick={()=>{closeModal();navigate(link.id)}}><link.icon size={17}/><span>{link.label}</span><Command class="arrow" size={15}/></button>{/each}
      {#each filterProjects(catalog.projects,command,'active','name').slice(0,8) as p}<button class="row project-row" onclick={()=>{closeModal();navigate('projects',p.id)}}><Folder size={17}/>{p.name}</button>{/each}
    </div>
  {:else if modal==='project' && draft}
    <form class="dialog-body" onsubmit={e=>{e.preventDefault();saveProject()}}><label>Nome<input required maxlength="255" bind:value={draft.name}></label><label>Descrição<textarea maxlength="2048" bind:value={draft.description}></textarea></label><label>Tags<input maxlength="256" bind:value={draft.tags}></label><label class="check"><input type="checkbox" bind:checked={draft.favorite}> Favorito</label><label class="check"><input type="checkbox" bind:checked={draft.archived}> Arquivado</label><button class="primary" disabled={busy}>Salvar</button></form>
  {:else if modal==='item' && item}
    <form class="dialog-body" onsubmit={e=>{e.preventDefault();saveItem()}}><label>Título<input required maxlength="255" bind:value={item.title}></label><label>Texto<textarea rows="5" maxlength="8192" bind:value={item.body}></textarea></label><label>Tags<input maxlength="256" bind:value={item.tags}></label>{#if item.task}<label>Prioridade<select bind:value={item.priority}><option value={0}>Baixa</option><option value={1}>Normal</option><option value={2}>Alta</option></select></label><label>Data<input type="date" bind:value={item.due}></label><label class="check"><input type="checkbox" bind:checked={item.done}> Concluída</label>{/if}<label class="check"><input type="checkbox" bind:checked={item.archived}> Arquivada</label><button class="primary" disabled={busy}>Salvar</button></form>
  {:else if modal==='import'}
    <div class="dialog-body">{#each candidates as candidate}<label class="check"><input type="checkbox" value={candidate.key} bind:group={chosen}><code>{candidate.path}</code></label>{:else}<p>Nenhum projeto identificado na pasta selecionada.</p>{/each}
      <button class="primary" disabled={!chosen.length||busy} onclick={()=>run(async()=>{const failures=await api<string[]>('import',{keys:chosen});await catalogLoad();closeModal();message=failures.length?chosen.length-failures.length+' importados · '+failures.length+' indisponíveis ou duplicados':chosen.length+' projetos importados'})}>Autorizar e importar</button>
    </div>
  {:else if project}
    <div class="dialog-body">
      {#if modal==='remove'}<p>Remover {project.name} e seus registros locais? Os arquivos do projeto serão preservados.</p>
      {:else if modal==='revoke'}<p>Revogar a autorização de leitura de {project.name}?</p>
      {:else if modal==='codex'}<p>Revise a pasta e suas configurações antes de executar o comando no terminal.</p><pre>codex -C {quoteShell(project.path)}</pre>
      {:else}<p>Abrir {project.name} em {modal==='editor'?'VSCode':'Konsole'}? A ferramenta externa pode carregar configurações locais.</p>{/if}
      <button class="primary" disabled={busy} onclick={()=>{
        const target=modal; const id=project?.id; const path=project?.path
        if(!id)return
        if(target==='codex'&&path){closeModal();copy('codex -C '+quoteShell(path));return}
        void run(async()=>{if(target==='remove'||target==='revoke'){await api(target,{id});await catalogLoad();stack=null}else await api('open_external',{id,action:target});closeModal()})
      }}>{modal==='codex'?'Copiar comando':'Confirmar'}</button>
    </div>
  {/if}
  {#if error}<p class="state error" role="alert">{error}</p>{/if}
</dialog>

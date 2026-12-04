import { describe, expect, it } from 'vitest'
import { emptyItem, filterProjects, quoteShell } from './model'
import { demoInvoke } from './demo'
import type { Catalog } from './model'

describe('catálogo e demonstração isolada', () => {
  it('busca por tags e ordena respeitando favoritos e arquivo', async () => {
    const {projects} = await demoInvoke('catalog',{}) as Catalog
    expect(filterProjects(projects,'design','favorites','name').map(p=>p.id)).toEqual([1])
    expect(filterProjects(projects,'','active','recent').map(p=>p.id)).toEqual([1,2,4,3])
    expect(filterProjects(projects,'','archived','name')).toEqual([])
  })

  it('distingue Git ausente, acesso revogado e ferramenta ausente', async () => {
    expect(await demoInvoke('git',{id:4})).toBeNull()
    await expect(demoInvoke('entries',{id:3,path:'.'})).rejects.toThrow('sem autorização')
    expect(await demoInvoke('tools',{})).toEqual(expect.arrayContaining([expect.objectContaining({name:'Docker',path:null})]))
  })

  it('permite notas e temas na sessão de demonstração', async () => {
    await demoInvoke('save_item',{item:{...emptyItem(1,false),title:'Nota fictícia'}})
    await demoInvoke('theme',{value:'light'})
    const state = await demoInvoke('catalog',{}) as Catalog
    expect(state.items[0].title).toBe('Nota fictícia')
    expect(state.theme).toBe('light')
  })

  it('escapa aspas e preserva o caminho como um único argumento', () => {
    expect(quoteShell("/tmp/projeto 'a'")).toBe("'"+"/tmp/projeto "+"'"+"\\''"+"a"+"'"+"\\''"+"'")
  })
})

it('exporta próximo passo, checklist e objetivo de versão em Markdown', async () => {
  const {plannerMarkdown} = await import('./planner')
  const task = emptyItem(1,true)
  task.title = 'Revisar <HTML>'
  task.planner!.next = true
  task.planner!.milestone = '2.0'
  task.planner!.checklist = [{label:'Validar evidências',done:true}]
  const markdown = plannerMarkdown('Atlas', [task])
  expect(markdown).toContain('## Revisar &lt;HTML&gt;')
  expect(markdown).toContain('2.0')
  expect(markdown).toContain('Próximo passo')
  expect(markdown).toContain('- [x] Validar evidências')
})

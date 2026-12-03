import { expect, test } from '@playwright/test'
import { mkdirSync } from 'node:fs'

test('demonstração no navegador: busca, arquivo, Git, notas, temas e erro',async({page})=>{
  await page.goto('/')
  await expect(page.getByText('Dados fictícios')).toBeVisible()
  await page.keyboard.press('Control+k')
  await page.getByRole('searchbox',{name:'Buscar páginas e projetos'}).fill('Atlas')
  await page.getByRole('dialog').getByRole('button',{name:'Atlas de componentes'}).click()
  await expect(page.getByText('Framework · Svelte')).toBeVisible()
  await page.getByRole('button',{name:'Git',exact:true}).click()
  await expect(page.getByRole('heading',{name:'main',exact:true})).toBeVisible()
  await expect(page.getByText(/Objetos Git em packfiles/)).toBeVisible()
  await expect(page.getByText(/A divergência upstream/)).toBeVisible()
  await page.getByRole('button',{name:'File Explorer',exact:true}).click()
  await page.getByRole('button',{name:'README.md'}).click()
  await expect(page.getByText('# Projeto de demonstração',{exact:false})).toBeVisible()
  await page.getByRole('button',{name:'Notas e tarefas',exact:true}).click()
  await page.getByRole('button',{name:'Nova tarefa'}).click()
  await page.getByLabel('Título').fill('Testar instrumentação')
  await page.getByRole('button',{name:'Salvar'}).click()
  await expect(page.getByText('Testar instrumentação')).toBeVisible()
  await page.getByRole('button',{name:'Preferências',exact:true}).click()
  await page.getByRole('button',{name:'Claro',exact:true}).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme','light')
  await page.getByRole('button',{name:'Projeto',exact:true}).click()
  await expect(page.getByRole('alert')).toHaveText('Disponível na janela desktop.')
})

for (const [width,height] of [[1920,1080],[1440,900],[1280,720],[1024,768]]) {
  test(`visão geral em ${width} × ${height}`,async({page})=>{
    await page.setViewportSize({width,height})
    await page.emulateMedia({colorScheme:'dark',reducedMotion:'reduce'})
    await page.goto('/')
    await expect(page.getByRole('button',{name:/Projetos ativos 4/})).toBeVisible()
    const overflow = await page.evaluate(()=>document.documentElement.scrollWidth > innerWidth)
    expect(overflow).toBe(false)
    if (process.env.CAPTURE_DEMO === '1') {
      mkdirSync('docs/screenshots',{recursive:true})
      await page.screenshot({path:`docs/screenshots/browser-${width}x${height}.png`})
    }
  })
}

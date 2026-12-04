import type { Item } from './model'

export const checklistTemplates = [
  { name:'Preparação de release', entries:['Revisar mudanças da versão','Validar pacote de distribuição','Preparar notas da versão'] },
  { name:'Correção de bug', entries:['Registrar comportamento observado','Corrigir a causa','Verificar regressão'] },
  { name:'Implementação de funcionalidade', entries:['Definir critérios de aceitação','Implementar o fluxo principal','Verificar os casos de erro'] },
  { name:'Validação de segurança', entries:['Revisar a fronteira de autorização','Validar com fixtures controladas','Registrar evidências e limitações'] },
  { name:'Revisão de código', entries:['Ler alterações e chamadores','Verificar efeitos nos testes','Registrar os pontos da revisão'] },
]

export function itemStatus(item:Item) {
  return item.archived ? 'Arquivada' : item.done ? 'Concluída' : item.planner?.in_progress ? 'Em andamento' : 'Pendente'
}

function markdownText(value:string) {
  return value.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
    .replace(/[\\`*_{}\[\]()!#~|]/g, '\\$&').replace(/\r?\n/g, ' ')
}

export function plannerMarkdown(project:string, items:Item[]) {
  return [
    '# ' + markdownText(project),
    ...items.flatMap(item=>[
      '## ' + markdownText(item.title),
      item.task ? itemStatus(item)+' · Prioridade '+['baixa','normal','alta'][item.priority] : 'Nota técnica',
      ...[item.planner?.category, item.planner?.milestone, item.tags, item.due].filter(Boolean).map(value=>markdownText(value!)),
      ...(item.planner?.next ? ['Próximo passo'] : []),
      ...(item.body ? [markdownText(item.body)] : []),
      ...(item.planner?.checklist.map(entry=>'- ['+(entry.done?'x':' ')+'] '+markdownText(entry.label)) ?? []),
    ]),
  ].join('\n\n')+'\n'
}

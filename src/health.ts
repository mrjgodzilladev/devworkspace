import type { Project, Stack, Tool } from './model'
import { requirementStatus } from './model'

export interface Diagnostic {
  id:string
  category:string
  state:'Observado'|'Atenção'|'Inconclusivo'
  evidence:string
  explanation:string
  recommendation:string
  limits:string
}

export function projectHealth(project:Project, stack:Stack|undefined, tools:Tool[]|null):Diagnostic[] {
  if (!project.authorized) return [{
    id:'access-revoked', category:'Acesso', state:'Atenção', evidence:'Catálogo local',
    explanation:'A autorização de leitura está revogada.',
    recommendation:'Use Localizar novamente para conceder acesso a uma pasta.',
    limits:'O catálogo e o planejamento continuam disponíveis.',
  }]
  const result:Diagnostic[] = []
  if (project.git_checked != null && project.git_changed !== false) {
    const observed = project.git_changed === true
    result.push({
      id:observed?'git-changes':'git-partial', category:'Git',
      state:observed?'Observado':'Inconclusivo', evidence:'Última inspeção Git registrada',
      explanation:observed?'Foram observadas alterações locais.':'A inspeção Git não determinou o estado da pasta.',
      recommendation:'Consulte as alterações e os limites no Git Observatory.',
      limits:'O registro descreve a inspeção anterior e pode estar desatualizado.',
    })
  }
  if (!stack) return result
  const sources = stack.evidence.filter(item=>item.category==='Manifest'||item.category==='Documentação')
  for (const source of sources) result.push({
    id:'file:'+source.source, category:source.category, state:'Observado', evidence:source.source,
    explanation:'Entrada encontrada no projeto.', recommendation:'Consulte os arquivos do projeto para detalhes.',
    limits:'A presença do arquivo não verifica seu conteúdo ou a execução de testes.',
  })
  for (const requirement of stack.requirements) {
    const state = requirementStatus(requirement,tools)
    if (state === 'Versão exata atendida') continue
    result.push({
      id:'runtime:'+requirement.source+':'+requirement.tool, category:'Toolchain',
      state:state==='Versão exata diferente'?'Atenção':'Inconclusivo',
      evidence:requirement.source+' · '+requirement.value, explanation:state,
      recommendation:'Consulte os requisitos declarados e o inventário local.',
      limits:'A comparação automática cobre versões exatas de Node.js e npm no escopo consultado.',
    })
  }
  return result
}

# Contas a pagar (versão para notebook)

Programa de desktop para Windows ou macOS. Os dados ficam guardados no próprio computador, separados do navegador e do celular.

## Antes de começar

Instale o **Node.js** (versão LTS) em https://nodejs.org. Ele é necessário só para gerar o instalador.

## Passo a passo

1. Abra o terminal (Prompt de Comando ou PowerShell no Windows; Terminal no Mac) dentro desta pasta.
2. Instale as dependências:
   ```
   npm install
   ```
3. Para testar antes de instalar:
   ```
   npm start
   ```
4. Para gerar o instalador:
   ```
   npm run dist
   ```
   O arquivo aparece na pasta `dist/`. No Windows será um instalador `.exe`; no Mac, um `.dmg`. Você pode gerar só o do sistema que está usando.

## Observações

- No Mac, o aplicativo não tem assinatura da Apple, então na primeira abertura é preciso ir em **Ajustes do Sistema > Privacidade e Segurança** e clicar em **Abrir mesmo assim**.
- No Windows, o SmartScreen pode alertar sobre um app desconhecido. Clique em **Mais informações > Executar mesmo assim**.
- Os dados desta versão não passam para o celular nem para o link do Claude. Para trocar de versão, anote as contas manualmente.
- O app usa a fonte Oxygen e as bibliotecas de gráficos e fontes online, então precisa de internet na primeira abertura.

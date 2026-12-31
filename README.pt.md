# MULTICMD

**Todos os seus terminais do Windows, juntos.** Uma aplicação que reúne vários terminais `cmd` e
PowerShell numa só janela: espaços de trabalho numa barra lateral, terminais que pode dividir e
arrastar como janelas encaixadas, avisos quando algo acontece num espaço que não está a ver, um
bloco de notas, uma lista de comandos úteis, temas claro e escuro e escolha de letra.
É feita para uso pessoal: **não** recolhe, não envia e não partilha dados.

## Instalar

Precisa do Windows 10 ou 11 (64 bits). Não precisa de ser administrador.

**PowerShell**

```powershell
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; & ([scriptblock]::Create((irm https://github.com/AntonioR403/MULTICMD/releases/latest/download/install.ps1)))
```

**CMD**

```bat
powershell -NoProfile -ExecutionPolicy Bypass -Command "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; & ([scriptblock]::Create((irm https://github.com/AntonioR403/MULTICMD/releases/latest/download/install.ps1)))"
```

Troque `UTILIZADOR/REPOSITORIO` pelo utilizador e repositório do GitHub onde publicar o projeto.

> A primeira parte de cada comando (`SecurityProtocol … Tls12`) é necessária no Windows PowerShell 5.1;
> sem ela aparece *«Pedido abortado: A ligação terminou inesperadamente»*, porque o GitHub só aceita
> TLS 1.2 ou mais recente. A versão tem de existir primeiro (veja «Publicar uma versão»), senão o
> GitHub responde *404 Not Found*.

O instalador põe o `multicmd.exe` em `%LOCALAPPDATA%\Programs\MULTICMD`, junta essa pasta ao `PATH`,
cria um atalho no Menu Iniciar e uma entrada em *Definições → Aplicações → Aplicações instaladas*.
Depois abra uma janela **nova** de CMD ou PowerShell e escreva:

```
multicmd
```

Se tiver o `multicmd.exe` de outra forma (um zip, ou compilado por si), abra a aplicação e vá a
*Definições → Geral → Abrir pelo CMD e pelo PowerShell → Ativar o comando*: faz o mesmo passo do
`PATH` sem o instalador (e *Desativar o comando* desfaz).

## Desinstalar

*Definições → Aplicações → Aplicações instaladas → MULTICMD → Desinstalar*, ou:

```
multicmd --uninstall
```

Funciona no CMD e no PowerShell e **não precisa de scripts do PowerShell**: o próprio programa
desinstala-se (uma janela pede confirmação). Se o comando `multicmd` não estiver disponível, use
`"%LOCALAPPDATA%\Programs\MULTICMD\multicmd.exe" --uninstall` no CMD, ou
`& "$env:LOCALAPPDATA\Programs\MULTICMD\multicmd.exe" --uninstall` no PowerShell.

As notas, as definições e os idiomas adicionados ficam em `%APPDATA%\MULTICMD` e são mantidos,
a não ser que acrescente `--remove-data`. Outras opções: `--yes` (não perguntar) e `--quiet`
(sem janelas, para scripts).

## Publicar uma versão

1. Envie esta pasta para um repositório no GitHub.
2. Crie e envie uma etiqueta de versão:

   ```powershell
   git tag v0.1.0
   git push origin v0.1.0
   ```

3. A automatização *release* compila o programa no Windows e publica o `multicmd-windows-x64.zip`,
   o `install.ps1` (já com o nome do repositório) e o `install.cmd`. A partir daí os comandos
   de instalação acima funcionam.

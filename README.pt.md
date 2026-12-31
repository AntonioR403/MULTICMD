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
& ([scriptblock]::Create((irm https://github.com/AntonioR403/MULTICMD/releases/latest/download/install.ps1)))
```

**CMD**

```bat
powershell -NoProfile -ExecutionPolicy Bypass -Command "& ([scriptblock]::Create((irm https://github.com/AntonioR403/MULTICMD/releases/latest/download/install.ps1)))"
```

O instalador põe o `multicmd.exe` em `%LOCALAPPDATA%\Programs\MULTICMD`, junta essa pasta ao `PATH`,
cria um atalho no Menu Iniciar e uma entrada em *Definições → Aplicações → Aplicações instaladas*.
Depois abra uma janela **nova** de CMD ou PowerShell e escreva:

```
multicmd
```

## Desinstalar

*Definições → Aplicações → Aplicações instaladas → MULTICMD → Desinstalar*, ou:

```powershell
& "$env:LOCALAPPDATA\Programs\MULTICMD\uninstall.ps1"
```

As notas, as definições e os idiomas adicionados ficam em `%APPDATA%\MULTICMD` e são mantidos,
a não ser que acrescente `-RemoveData`.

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

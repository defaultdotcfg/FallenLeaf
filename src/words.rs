//! what the menu says, in the languages it speaks. The Portuguese is what the others are found by
use std::fmt::Display;

/// their short names, for the file and as the console has them, and what each calls itself
pub const TONGUES: [(&str, &str); 3] = [("pt", "Português"), ("en", "English"), ("es", "Español")];
pub const FILE: &str = "idioma.txt";

#[cfg(not(test))]
mod kept {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NOW: AtomicUsize = AtomicUsize::new(0);
    pub fn now() -> usize { NOW.load(Ordering::Relaxed) }
    pub fn set(tongue: usize) { NOW.store(tongue, Ordering::Relaxed) }
}
/// each test in its own
#[cfg(test)]
mod kept {
    use std::cell::Cell;
    thread_local!(static NOW: Cell<usize> = const { Cell::new(0) });
    pub fn now() -> usize { NOW.get() }
    pub fn set(tongue: usize) { NOW.set(tongue) }
}

pub fn now() -> usize {
    kept::now()
}

pub fn speak(tongue: usize) {
    kept::set(tongue % TONGUES.len());
}

pub fn english() -> bool {
    now() == 1
}

/// the one that was kept, else the console's, else English
pub fn pick(kept: Option<&str>, console: &str) -> usize {
    let find = |text: &str| TONGUES.iter().position(|(short, _)| text.trim().to_ascii_lowercase().split(['-', '_']).next() == Some(short));
    kept.and_then(find).or_else(|| find(console)).unwrap_or(1)
}

fn found(text: &str) -> Option<&'static str> {
    WORDS.iter().find(|row| row[0] == text).map(|row| row[now()])
}

/// in the language of now. What isn't among the words stays as it is
pub fn t(text: &'static str) -> &'static str {
    if now() == 0 { text } else { found(text).unwrap_or(text) }
}

/// the same for what was said elsewhere
pub fn known(text: String) -> String {
    if now() == 0 { text } else { found(&text).map_or(text, str::to_owned) }
}

/// w/ {0}, {1} and so on filled in
pub fn tf(text: &'static str, with: &[&dyn Display]) -> String {
    let (mut out, mut rest) = (String::new(), t(text));
    while let Some(at) = rest.find('{') {
        out += &rest[..at];
        let which = rest[at + 1..].bytes().next().map_or(0, |digit| digit.wrapping_sub(b'0') as usize);
        if let Some(one) = with.get(which) {
            out += &one.to_string();
        }
        rest = &rest[(at + 3).min(rest.len())..];
    }
    out + rest
}

pub const WORDS: &[[&str; 3]] = &[
    ["Personagem", "Character", "Personaje"],
    ["Roupas", "Clothes", "Ropa"],
    ["Sexo", "Gender", "Sexo"],
    ["Penteado", "Hairstyle", "Peinado"],
    ["Cor do cabelo", "Hair colour", "Color de pelo"],
    ["Rosto", "Face", "Cara"],
    ["Cor dos olhos", "Eye colour", "Color de ojos"],
    ["Cor de pele", "Skin colour", "Color de piel"],
    ["Camiseta", "Shirt", "Camiseta"],
    ["Meias", "Socks", "Calcetines"],
    ["Sapatos", "Shoes", "Zapatos"],
    ["antes de mudar o visual", "before changing the look", "antes de cambiar el aspecto"],
    ["antes de restaurar", "before restoring", "antes de restaurar"],
    ["perfil apagado", "deleted profile", "perfil borrado"],
    ["feito por você", "made by you", "hecho por ti"],
    ["{2}/{1}/{0} às {3}:{4}", "{0}-{1}-{2} at {3}:{4}", "{2}/{1}/{0} a las {3}:{4}"],
    ["Perfil {0}", "Profile {0}", "Perfil {0}"],
    ["Não", "No", "No"],
    ["Sim", "Yes", "Sí"],
    ["+  Novo perfil", "+  New profile", "+  Nuevo perfil"],
    ["Jogar", "Play", "Jugar"],
    ["Montar cidade", "Set up town", "Crear pueblo"],
    ["Mudar visual", "Change look", "Cambiar aspecto"],
    ["Fazer backup", "Back up", "Hacer copia"],
    ["Restaurar backup", "Restore backup", "Restaurar copia"],
    ["Apagar perfil", "Delete profile", "Borrar perfil"],
    ["Atualizações", "Updates", "Actualizaciones"],
    ["Sair", "Exit", "Salir"],
    ["Apagar", "Delete", "Borrar"],
    ["Voltar", "Back", "Volver"],
    ["Cancelar", "Cancel", "Cancelar"],
    ["Salvar", "Save", "Guardar"],
    ["‹  Anterior", "‹  Previous", "‹  Anterior"],
    ["Próximo  ›", "Next  ›", "Siguiente  ›"],
    ["Sortear  ›", "New one  ›", "Otro  ›"],
    ["Sortear (Y)", "Pick at random (Y)", "Al azar (Y)"],
    ["Usar este", "Use this one", "Usar este"],
    ["Criar cidade", "Create town", "Crear pueblo"],
    ["Avançar", "Next", "Siguiente"],
    ["Confirmar", "Confirm", "Confirmar"],
    ["Fechar", "Close", "Cerrar"],
    ["Restaurar", "Restore", "Restaurar"],
    ["Apagar backup", "Delete backup", "Borrar copia"],
    ["Trocar de aba", "Switch tab", "Cambiar pestaña"],
    ["Alterar", "Change", "Cambiar"],
    ["Outro morador", "Other resident", "Otro habitante"],
    ["Trocar de mapa", "Switch map", "Cambiar de mapa"],
    ["Direcional", "D-pad", "Cruceta"],
    ["Mover a barraca", "Move the tent", "Mover la tienda"],
    ["Sortear", "Random", "Al azar"],
    ["Outra espécie", "Other species", "Otra especie"],
    ["Escolher ou tirar", "Add or remove", "Poner o quitar"],
    ["Salve ou cancele as mudanças antes de trocar de morador.", "Save or cancel your changes before switching residents.", "Guarda o cancela los cambios antes de cambiar de habitante."],
    ["Use letras, números ou espaços, até 8.", "Use letters, numbers or spaces, up to 8.", "Usa letras, números o espacios, hasta 8."],
    ["Não consegui sortear um mapa: {0}.", "Couldn't generate a map: {0}.", "No se pudo generar un mapa: {0}."],
    ["A cidade começa com cinco vizinhos. Tire um deles para pôr outro.", "The town starts with five villagers. Remove one to add another.", "El pueblo empieza con cinco vecinos. Quita uno para poner otro."],
    ["Você já escolheu os cinco vizinhos. Tire um deles para sortear outro no lugar.", "You have already chosen all five villagers. Remove one to pick another at random.", "Ya elegiste a los cinco vecinos. Quita uno para sacar otro al azar."],
    ["Sair do assistente? O que você montou será perdido.", "Leave the setup? What you have prepared will be lost.", "¿Salir del asistente? Se perderá lo que has preparado."],
    ["Escreva primeiro o seu nome.", "Enter your name first.", "Escribe primero tu nombre."],
    ["Escreva primeiro o nome da cidade.", "Enter the town's name first.", "Escribe primero el nombre del pueblo."],
    ["{0} está pronta! Aperte Jogar: você já chega como prefeito, com o cartão de cidadão e a barraca montada.", "{0} is ready! Press Play: you arrive as mayor, with your Town Pass Card and your tent set up.", "¡{0} ya existe! Pulsa Jugar: llegas ya con la alcaldía, tu tarjeta de ciudadano y la tienda montada."],
    ["A cidade não foi criada: {0}.", "The town was not created: {0}.", "No se creó el pueblo: {0}."],
    ["Seu nome, até 8 letras", "Your name, up to 8 letters", "Tu nombre, hasta 8 letras"],
    ["Nome da cidade, até 8 letras", "Town name, up to 8 letters", "Nombre del pueblo, hasta 8 letras"],
    ["Perfil criado. O jogo começa do zero nele: aperte Jogar para conhecer o Rover e criar sua cidade. O visual pode ser mudado aqui depois que você salvar no jogo.", "Profile created. Its game starts from scratch: press Play to meet Rover and create your town. You can change your look here after saving in the game.", "Perfil creado. El juego empieza de cero: pulsa Jugar para conocer a Fran y crear tu pueblo. Podrás cambiar el aspecto aquí después de guardar en el juego."],
    ["O save deste perfil está com problema: {0}. Restaure um backup antes de jogar.", "This profile's save has a problem: {0}. Restore a backup before playing.", "La partida de este perfil tiene un problema: {0}. Restaura una copia antes de jugar."],
    ["Esta peça não é uma das iniciais, e trocá-la aqui faria você perdê-la. Para mudar por aqui, vista antes no jogo uma das roupas com que se começa.", "This isn't one of the starting clothes, and changing it here would make you lose it. To change it here, first wear one of the starting clothes in the game.", "Esta prenda no es una de las iniciales y la perderías al cambiarla aquí. Para cambiarla, ponte antes en el juego una de las prendas iniciales."],
    ["Sair sem salvar o visual novo? As mudanças serão perdidas.", "Leave without saving the new look? Your changes will be lost.", "¿Salir sin guardar el nuevo aspecto? Se perderán los cambios."],
    ["Visual salvo. O save de antes ficou guardado nos backups.", "Look saved. The previous save was kept in the backups.", "Aspecto guardado. La partida anterior quedó entre las copias."],
    ["Nada foi mudado: {0}.", "Nothing was changed: {0}.", "No se cambió nada: {0}."],
    ["Backup feito e conferido.", "Backup made and verified.", "Copia hecha y comprobada."],
    ["O backup não foi feito: {0}.", "The backup was not made: {0}.", "No se hizo la copia: {0}."],
    ["Ainda não há backups.", "There are no backups yet.", "Aún no hay copias."],
    ["Colocar o backup de {0} no Perfil {1}?", "Put the backup from {0} into Profile {1}?", "¿Poner la copia del {0} en el Perfil {1}?"],
    ["O save atual dele vai para os backups antes.", "Its current save goes to the backups first.", "Su partida actual se guardará antes en las copias."],
    ["Apagar o backup de {0}? Ele some do cartão e não dá para desfazer.", "Delete the backup from {0}? It is removed from the card and this can't be undone.", "¿Borrar la copia del {0}? Se elimina de la tarjeta y no se puede deshacer."],
    ["Apagar o Perfil {0}?", "Delete Profile {0}?", "¿Borrar el Perfil {0}?"],
    ["O save dele vai para os backups e pode ser restaurado depois.", "Its save goes to the backups and can be restored later.", "Su partida irá a las copias y podrás restaurarla después."],
    ["Procurando uma versão nova...", "Looking for a new version...", "Buscando una versión nueva..."],
    ["O backup não foi apagado: {0}.", "The backup was not deleted: {0}.", "No se borró la copia: {0}."],
    ["Backup restaurado.", "Backup restored.", "Copia restaurada."],
    ["Perfil apagado.", "Profile deleted.", "Perfil borrado."],
    ["Não deu certo: {0}.", "It didn't work: {0}.", "No funcionó: {0}."],
    ["Save com problema", "Save has a problem", "Partida con problemas"],
    ["Restaure um backup", "Restore a backup", "Restaura una copia"],
    ["{0}, mais {1} morador(es)", "{0}, {1} more resident(s)", "{0}, {1} habitante(s) más"],
    ["Jogo novo", "New game", "Juego nuevo"],
    ["Cidade ainda não criada", "Town not created yet", "Pueblo sin crear"],
    ["Portátil:", "Handheld:", "Portátil:"],
    ["Na base:", "Docked:", "En la base:"],
    ["Abrindo o jogo...", "Starting the game...", "Abriendo el juego..."],
    ["Selecionado", "Selected", "Elegido"],
    ["Feminino", "Female", "Femenino"],
    ["Masculino", "Male", "Masculino"],
    ["Aniversário: {0}", "Birthday: {0}", "Cumpleaños: {0}"],
    ["Aniversário:", "Birthday:", "Cumpleaños:"],
    ["Bells: {0}", "Bells: {0}", "Bayas: {0}"],
    ["Tempo de jogo: {0}", "Play time: {0}", "Tiempo de juego: {0}"],
    ["Com {0}", "With {0}", "Con {0}"],
    ["{0} de {1}", "{0} of {1}", "{0} de {1}"],
    ["{0} no total", "{0} in total", "{0} en total"],
    ["sem cidade", "no town", "sin pueblo"],
    ["Visual de {0}", "{0}'s look", "Aspecto de {0}"],
    ["Ainda não salvo", "Not saved yet", "Sin guardar"],
    ["Como está no jogo", "As it is in the game", "Como está en el juego"],
    ["do jogo", "from game", "del juego"],
    ["Como começar?", "How to begin?", "¿Cómo empezar?"],
    ["Montar minha cidade agora", "Set up my town now", "Crear mi pueblo ahora"],
    ["Nome, aniversário, visual, mapa, barraca e vizinhos, tudo escolhido aqui. O jogo já abre na cidade, com o cartão de cidadão.", "Name, birthday, look, map, tent and villagers, all chosen here. The game opens right in your town, with your Town Pass Card.", "Nombre, cumpleaños, aspecto, mapa, tienda y vecinos, todo se elige aquí. El juego se abre ya en el pueblo, con tu tarjeta de ciudadano."],
    ["Começar do jeito do jogo", "Begin the game's own way", "Empezar como en el juego"],
    ["A viagem de trem com o Rover e todas as conversas do primeiro dia.", "The train ride with Rover and every conversation of the first day.", "El viaje en tren con Fran y todas las conversaciones del primer día."],
    ["Passo {0} de {1}", "Step {0} of {1}", "Paso {0} de {1}"],
    ["Como você se chama?", "What's your name?", "¿Cómo te llamas?"],
    ["Até 8 letras. Os vizinhos vão chamar você assim. Não dá para mudar depois.", "Up to 8 letters. Villagers will call you this. It can't be changed later.", "Hasta 8 letras. Los vecinos te llamarán así. No se puede cambiar después."],
    ["Como se chama a sua cidade?", "What's your town called?", "¿Cómo se llama tu pueblo?"],
    ["Até 8 letras. Não dá para mudar depois.", "Up to 8 letters. It can't be changed later.", "Hasta 8 letras. No se puede cambiar después."],
    ["Toque aqui ou aperte A", "Tap here or press A", "Toca aquí o pulsa A"],
    ["Quando é o seu aniversário?", "When is your birthday?", "¿Cuándo es tu cumpleaños?"],
    ["Dia", "Day", "Día"],
    ["Mês", "Month", "Mes"],
    ["No dia, os vizinhos fazem festa.", "Villagers celebrate it on the day.", "Ese día, los vecinos lo celebran."],
    ["Dá para mudar depois, aqui no menu", "You can change it later in this menu", "Puedes cambiarlo después en este menú"],
    ["Mapa {0} de {1} já sorteados", "Map {0} of {1} generated so far", "Mapa {0} de {1} generados"],
    ["Os anteriores ficam guardados.", "Previous ones are kept.", "Los anteriores se conservan."],
    ["Mova a barraca pelos lugares claros, onde ela cabe. Depois ela vira a sua casa e não muda de lugar.", "Move the tent around the bright spots, where it fits. It later becomes your house and stays there.", "Mueve la tienda por las zonas claras, donde cabe. Después será tu casa y no cambiará de sitio."],
    ["Prefeitura", "Town Hall", "Ayuntamiento"],
    ["Praça", "Plaza", "Plaza"],
    ["Estação", "Station", "Estación"],
    ["Casas dos vizinhos", "Villagers' houses", "Casas de vecinos"],
    ["Ponte", "Bridge", "Puente"],
    ["Cais", "Dock", "Muelle"],
    ["Sua barraca", "Your tent", "Tu tienda"],
    ["sorteado", "random", "al azar"],
    ["Por sorteio", "Random", "Al azar"],
    ["Vizinhos", "Villagers", "Vecinos"],
    ["Os cinco por sorteio, como no jogo.", "All five at random, as in the game.", "Los cinco al azar, como en el juego."],
    ["{0} e mais {1} por sorteio.", "{0} and {1} more at random.", "{0} y {1} más al azar."],
    ["menos de 1 min", "less than 1 min", "menos de 1 min"],
    ["o repositório não existe ou ainda não tem versões publicadas", "the repository doesn't exist or has no releases yet", "el repositorio no existe o aún no tiene versiones publicadas"],
    ["o GitHub respondeu: {0}", "GitHub answered: {0}", "GitHub respondió: {0}"],
    ["não entendi a resposta do GitHub", "GitHub's answer made no sense", "no entendí la respuesta de GitHub"],
    ["a versão \"{0}\" não tem número", "version \"{0}\" has no number", "la versión \"{0}\" no tiene número"],
    ["Você tem a versão {0}. O projeto ainda não está no GitHub. Quando estiver, é só gravar dono/repositorio no arquivo atualizacoes.txt, na pasta do jogo.", "You have version {0}. No GitHub repository is set. To check for updates, write owner/repository in the file atualizacoes.txt, in the game's folder.", "Tienes la versión {0}. No hay un repositorio de GitHub configurado. Para buscar versiones, escribe dueño/repositorio en el archivo atualizacoes.txt, en la carpeta del juego."],
    ["O arquivo atualizacoes.txt precisa ter só dono/repositorio.", "The file atualizacoes.txt must hold only owner/repository.", "El archivo atualizacoes.txt debe tener solo dueño/repositorio."],
    ["Não consegui falar com o GitHub (erro {0}). Veja se o console está na internet.", "Couldn't reach GitHub (error {0}). Check that the console is online.", "No se pudo conectar con GitHub (error {0}). Comprueba que la consola tenga internet."],
    ["Há uma versão nova: {0}. Você tem a {1}. Ela está em github.com/{2}", "There is a new version: {0}. You have {1}. Get it at github.com/{2}", "Hay una versión nueva: {0}. Tienes la {1}. Está en github.com/{2}"],
    ["Você já tem a versão mais nova. A do GitHub é {0}, a sua é {1}.", "You already have the newest version. GitHub has {0}, yours is {1}.", "Ya tienes la versión más nueva. La de GitHub es {0}, la tuya es {1}."],
    ["Não deu para saber: {0}.", "Couldn't find out: {0}.", "No se pudo saber: {0}."],
    ["O jogo não carregou: {0}", "The game didn't load: {0}", "El juego no se cargó: {0}"],
    ["Econômico", "Power saver", "Económico"],
    ["Equilibrado", "Balanced", "Equilibrado"],
    ["Máximo", "Maximum", "Máximo"],
    ["Na base: {0}p, {1}x", "Docked: {0}p, {1}x", "En la base: {0}p, {1}x"],
    ["Portátil: {0} ({1}x, {2} MHz)", "Handheld: {0} ({1}x, {2} MHz)", "Portátil: {0} ({1}x, {2} MHz)"],
    ["não consegui {0} {1}: {2}", "couldn't {0} {1}: {2}", "no se pudo {0} {1}: {2}"],
    ["criar", "create", "crear"],
    ["abrir", "open", "abrir"],
    ["ler", "read", "leer"],
    ["gravar", "write", "escribir"],
    ["reler", "read back", "releer"],
    ["terminar", "finish", "terminar"],
    ["apagar", "delete", "borrar"],
    ["mover", "move", "mover"],
    ["trocar", "replace", "reemplazar"],
    ["{0} não ficou igual ao original", "{0} doesn't match the original", "{0} no quedó igual al original"],
    ["{0} não ficou como devia", "{0} didn't come out right", "{0} no quedó como debía"],
    ["este perfil ainda não tem save", "this profile has no save yet", "este perfil aún no tiene partida"],
    ["há backups demais com esta hora", "there are too many backups with this time", "hay demasiadas copias con esta hora"],
    ["isso não é um backup", "that isn't a backup", "eso no es una copia"],
    ["este perfil tem fotos mas não tem save, copie as fotos antes", "this profile has photos but no save, copy the photos first", "este perfil tiene fotos pero no partida, copia antes las fotos"],
    ["o save novo não ficou como devia, nada foi trocado", "the new save didn't come out right, nothing was replaced", "la partida nueva no quedó como debía, no se reemplazó nada"],
    ["o save tem {0} bytes, o esperado é {1}", "the save has {0} bytes, {1} were expected", "la partida tiene {0} bytes, se esperaban {1}"],
    ["o save não confere em {0}", "the save's checksum is wrong at {0}", "la partida no es válida en {0}"],
    ["aparência fora do que o jogo tem", "a look the game doesn't have", "un aspecto que el juego no tiene"],
    ["só uma roupa inicial pode ser trocada por outra", "only starting clothes can be changed", "solo se puede cambiar una prenda inicial"],
    ["a barraca não cabe nesse lugar", "the tent doesn't fit there", "la tienda no cabe en ese lugar"],
    ["não há lugar para a barraca", "there's no room for the tent", "no hay lugar para la tienda"],
    ["o modelo do save não é o esperado", "the save template isn't the expected one", "el modelo de partida no es el esperado"],
    ["o jogo desenhou um mapa que não conheço", "the game drew an unknown map", "el juego dibujó un mapa desconocido"],
    ["não há onde pôr a barraca neste mapa", "this map has nowhere to put the tent", "no hay dónde poner la tienda en este mapa"],
    ["falta o mapa", "the map is missing", "falta el mapa"],
    ["o relógio do console não respondeu", "the console's clock didn't answer", "el reloj de la consola no respondió"],
    ["acerte a data do console antes", "set the console's date first", "ajusta antes la fecha de la consola"],
    ["o jogo não fez o mapa", "the game didn't make the map", "el juego no hizo el mapa"],
    ["Seu nome", "Your name", "Tu nombre"],
    ["Sua cidade", "Your town", "Tu pueblo"],
    ["Seu aniversário", "Your birthday", "Tu cumpleaños"],
    ["Sua aparência", "Your look", "Tu aspecto"],
    ["O mapa", "The map", "El mapa"],
    ["Lugar da barraca", "Where the tent goes", "Lugar de la tienda"],
    ["Tudo certo?", "All good?", "¿Todo bien?"],
    ["Janeiro", "January", "Enero"],
    ["Fevereiro", "February", "Febrero"],
    ["Março", "March", "Marzo"],
    ["Abril", "April", "Abril"],
    ["Maio", "May", "Mayo"],
    ["Junho", "June", "Junio"],
    ["Julho", "July", "Julio"],
    ["Agosto", "August", "Agosto"],
    ["Setembro", "September", "Septiembre"],
    ["Outubro", "October", "Octubre"],
    ["Novembro", "November", "Noviembre"],
    ["Dezembro", "December", "Diciembre"],
    ["Preguiçoso", "Lazy", "Perezoso"],
    ["Atlético", "Jock", "Atlético"],
    ["Rabugento", "Cranky", "Gruñón"],
    ["Convencido", "Smug", "Esnob"],
    ["Meiga", "Normal", "Normal"],
    ["Animada", "Peppy", "Alegre"],
    ["Esnobe", "Snooty", "Presumida"],
    ["Irmãzona", "Sisterly", "Dulce"],
    ["avestruz", "ostrich", "avestruz"],
    ["cabra", "goat", "cabra"],
    ["cachorro", "dog", "perro"],
    ["canguru", "kangaroo", "canguro"],
    ["cavalo", "horse", "caballo"],
    ["cervo", "deer", "ciervo"],
    ["coala", "koala", "koala"],
    ["coelho", "rabbit", "conejo"],
    ["elefante", "elephant", "elefante"],
    ["esquilo", "squirrel", "ardilla"],
    ["galinha", "chicken", "gallina"],
    ["gato", "cat", "gato"],
    ["gorila", "gorilla", "gorila"],
    ["hamster", "hamster", "hámster"],
    ["hipopótamo", "hippo", "hipopótamo"],
    ["jacaré", "alligator", "caimán"],
    ["leão", "lion", "león"],
    ["lobo", "wolf", "lobo"],
    ["macaco", "monkey", "mono"],
    ["ovelha", "sheep", "oveja"],
    ["pato", "duck", "pato"],
    ["pinguim", "penguin", "pingüino"],
    ["porco", "pig", "cerdo"],
    ["pássaro", "bird", "pájaro"],
    ["rato", "mouse", "ratón"],
    ["rinoceronte", "rhino", "rinoceronte"],
    ["sapo", "frog", "rana"],
    ["tamanduá", "anteater", "oso hormiguero"],
    ["tigre", "tiger", "tigre"],
    ["touro", "bull", "toro"],
    ["ursinho", "cub", "osito"],
    ["urso", "bear", "oso"],
    ["vaca", "cow", "vaca"],
    ["águia", "eagle", "águila"],
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_language_has_the_same_places_to_fill() {
        let places = |text: &str| { let mut all: Vec<char> = text.split('{').skip(1).map(|part| { assert_eq!(part.as_bytes()[1], b'}', "{text}"); part.chars().next().unwrap() }).collect(); all.sort_unstable(); all };
        for (n, row) in WORDS.iter().enumerate() {
            assert!(row.iter().all(|text| !text.is_empty() && places(text) == places(row[0])), "{row:?}");
            assert!(WORDS[..n].iter().all(|other| other[0] != row[0]), "{row:?}");
        }
    }

    #[test]
    fn the_language_is_the_kept_one_or_the_consoles() {
        assert_eq!([pick(None, "pt-BR"), pick(None, "en-GB"), pick(None, "es-419"), pick(None, "ja"), pick(None, "")], [0, 1, 2, 1, 1]);
        assert_eq!((pick(Some("es\n"), "pt"), pick(Some("xx"), "pt")), (2, 0));
        assert_eq!(tf("{0} de {1}", &[&2, &9]), "2 de 9");
        speak(1);
        assert_eq!((t("Sair"), tf("Mapa {0} de {1} já sorteados", &[&1, &3]), t("Re-Tail")), ("Exit", "Map 1 of 3 generated so far".into(), "Re-Tail"));
        assert_eq!((known("falta o mapa".into()), known("falta o {0}".into())), ("the map is missing".into(), "falta o {0}".into()));
    }
}

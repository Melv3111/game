//! The shared lobby: join once with the code and stay for every game.

pub const MAX_PLAYERS: usize = 40;

/// What bots are called, so they pass for guests.
pub const BOT_NAMES: [&str; 44] = [
    "Andrea", "Miguel", "Bianca", "Joshua", "Trisha", "Carlo", "Nicole", "Paolo", "Jasmine", "Rafael", "Kyla",
    "Marco", "Sofia", "Gab", "Althea", "Enzo", "Denise", "Jerome", "Patricia", "Kenji", "Mika", "Daniel",
    "Yna", "Vince", "Camille", "Josh", "Ella", "Nathan", "Rhea", "Adrian", "Liza", "Ken", "Francine",
    "Luis", "Angel", "Iggy", "Bea", "Renz", "Dana", "Chino", "Mara", "Theo", "Pia", "Migs",
];

#[derive(Clone)]
pub struct Player {
    pub id: u32,
    pub name: String,
    /// Kept by the phone, so a reload gets the same seat back.
    pub token: String,
    pub online: bool,
    pub bot: bool,
    /// Has pressed Ready for the next game.
    pub ready: bool,
}

#[derive(Default)]
pub struct Lobby {
    pub players: Vec<Player>,
    next: u32,
}

impl Lobby {
    pub fn join(&mut self, name: &str, token: &str) -> Option<u32> {
        let name = clean_name(name);
        let seat = self
            .players
            .iter()
            .position(|p| !p.bot && !token.is_empty() && p.token == token)
            .or_else(|| {
                // A closed tab loses its token, so an offline seat with the same name is taken back.
                self.players
                    .iter()
                    .position(|p| !p.online && p.name.eq_ignore_ascii_case(&name))
            });
        if let Some(i) = seat {
            let p = &mut self.players[i];
            p.online = true;
            p.token = token.into();
            return Some(p.id);
        }
        if self.players.len() >= MAX_PLAYERS {
            return None;
        }
        let mut unique = name.clone();
        let mut n = 2;
        while self.players.iter().any(|p| p.name.eq_ignore_ascii_case(&unique)) {
            unique = format!("{name} {n}");
            n += 1;
        }
        self.next += 1;
        self.players.push(Player {
            id: self.next,
            name: unique,
            token: token.into(),
            online: true,
            bot: false,
            ready: false,
        });
        Some(self.next)
    }

    /// Adds a bot called `name`, or the first free name from `pick` onwards.
    pub fn add_bot(&mut self, name: &str, pick: usize) -> Option<u32> {
        let free = (0..BOT_NAMES.len())
            .map(|k| BOT_NAMES[(pick + k) % BOT_NAMES.len()])
            .find(|n| !self.players.iter().any(|p| p.name.eq_ignore_ascii_case(n)));
        let name = if name.trim().is_empty() { free.unwrap_or("Guest") } else { name };
        // Never takes over the seat of someone who dropped out.
        let away: Vec<u32> = self.players.iter().filter(|p| !p.online).map(|p| p.id).collect();
        for p in self.players.iter_mut().filter(|p| away.contains(&p.id)) {
            p.online = true;
        }
        let id = self.join(name, "");
        for p in self.players.iter_mut() {
            if away.contains(&p.id) {
                p.online = false;
            }
        }
        if let Some(p) = self.players.iter_mut().find(|p| Some(p.id) == id) {
            p.bot = true;
        }
        id
    }

    pub fn set_offline(&mut self, id: u32) {
        if let Some(p) = self.players.iter_mut().find(|p| p.id == id) {
            p.online = false;
        }
    }

    pub fn remove(&mut self, id: u32) {
        self.players.retain(|p| p.id != id);
    }
}

pub fn clean_name(name: &str) -> String {
    let s: String = name.trim().chars().filter(|c| !c.is_control()).take(12).collect();
    if s.is_empty() {
        "Player".into()
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejoin_keeps_the_seat() {
        let mut l = Lobby::default();
        let a = l.join("Ana", "t1").unwrap();
        let b = l.join("Ana", "t2").unwrap();
        assert_ne!(a, b);
        assert_eq!(l.players[1].name, "Ana 2");
        l.set_offline(a);
        assert_eq!(l.join("Ana", "t1"), Some(a));
        l.set_offline(a);
        assert_eq!(l.join("ana", "new-tab"), Some(a));
        assert_eq!(l.players.len(), 2);
    }
}

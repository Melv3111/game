//! The shared lobby: join once with the code and stay for every game.

pub const MAX_PLAYERS: usize = 40;

#[derive(Clone)]
pub struct Player {
    pub id: u32,
    pub name: String,
    /// Kept by the phone, so a reload gets the same seat back.
    pub token: String,
    pub online: bool,
    pub bot: bool,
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
        });
        Some(self.next)
    }

    pub fn add_bot(&mut self) {
        let n = self.players.iter().filter(|p| p.bot).count() + 1;
        if let Some(id) = self.join(&format!("Bot {n}"), "") {
            if let Some(p) = self.players.iter_mut().find(|p| p.id == id) {
                p.bot = true;
            }
        }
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

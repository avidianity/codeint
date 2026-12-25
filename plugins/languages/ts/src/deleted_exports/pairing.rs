use super::test_file::TestItem;

type Matches = fn(&TestItem, &TestItem) -> bool;

const STAGES: [Matches; 3] = [
    |base, head| base.titles == head.titles && base.wording.same_wording(&head.wording),
    |base, head| base.titles == head.titles && base.titles.last().is_some(),
    |base, head| base.wording.same_wording(&head.wording),
];

struct Pairing {
    head_of: Vec<Option<usize>>,
    taken: Vec<bool>,
}

impl Pairing {
    fn new(base: usize, head: usize) -> Pairing {
        Pairing {
            head_of: vec![None; base],
            taken: vec![false; head],
        }
    }

    fn join(&mut self, base: usize, head: Option<usize>) {
        if let Some(head) = head {
            self.head_of[base] = Some(head);
            self.taken[head] = true;
        }
    }

    fn match_first(&mut self, base: &[&TestItem], head: &[&TestItem], matches: Matches) {
        for (index, item) in base.iter().enumerate() {
            if self.head_of[index].is_none() {
                let found =
                    (0..head.len()).find(|&other| !self.taken[other] && matches(item, head[other]));
                self.join(index, found);
            }
        }
    }

    fn match_most_alike(&mut self, base: &[&TestItem], head: &[&TestItem]) {
        for (index, item) in base.iter().enumerate() {
            if self.head_of[index].is_none() {
                let found = (0..head.len())
                    .filter(|&other| {
                        !self.taken[other] && item.wording.resembles(&head[other].wording)
                    })
                    .max_by_key(|&other| item.wording.shared_pairs(&head[other].wording));
                self.join(index, found);
            }
        }
    }
}

pub(super) fn pair_cases(base: &[&TestItem], head: &[&TestItem]) -> Vec<Option<usize>> {
    let mut pairing = Pairing::new(base.len(), head.len());
    for stage in STAGES {
        pairing.match_first(base, head, stage);
    }
    pairing.match_most_alike(base, head);
    pairing.head_of
}

fn pair_same_wording(base: &[&TestItem], head: &[&TestItem]) -> Pairing {
    let mut pairing = Pairing::new(base.len(), head.len());
    pairing.match_first(base, head, |base, head| {
        base.wording.same_wording(&head.wording)
    });
    pairing
}

pub(super) fn pair_assertions(base: &[&TestItem], head: &[&TestItem]) -> Vec<Option<usize>> {
    let mut pairing = pair_same_wording(base, head);
    pairing.match_most_alike(base, head);
    pairing.head_of
}

pub(super) fn pair_moved(base: &[&TestItem], head: &[&TestItem]) -> Vec<Option<usize>> {
    pair_same_wording(base, head).head_of
}

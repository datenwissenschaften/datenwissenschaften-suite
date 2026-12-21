use super::W;
use cucumber::{given, then};
use toki_core::customers::Customer;
use toki_core::projects::Project;

impl W {
    pub fn customer_id(&mut self, name: &str) -> i64 {
        let customers = self.store().customers().unwrap();
        customers.iter().find(|c| c.name == name).and_then(|c| c.id).expect("customer")
    }

    pub fn project(&mut self, name: &str) -> Project {
        let projects = self.store().projects().unwrap();
        projects.into_iter().find(|p| p.name == name).expect("project")
    }

    pub fn project_id(&mut self, name: &str) -> i64 {
        self.project(name).id.expect("saved project")
    }
}

#[given(expr = "a customer {string}")]
fn a_customer(w: &mut W, name: String) {
    let customer = Customer {
        short_name: name.clone(),
        name,
        ..Customer::default()
    };
    w.store().save_customer(&customer).unwrap();
}

#[then(expr = "there is a customer {string}")]
fn has_customer(w: &mut W, name: String) {
    let names: Vec<String> = w.store().customers().unwrap().into_iter().map(|c| c.name).collect();
    assert!(names.contains(&name), "{names:?}");
}

#[given(expr = "a project {string} of {string}")]
fn a_project(w: &mut W, name: String, customer: String) {
    let project = Project {
        customer_id: w.customer_id(&customer),
        name,
        ..Project::default()
    };
    w.store().save_project(&project).unwrap();
}

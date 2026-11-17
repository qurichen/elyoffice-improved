use super::*;
use gpui::TestAppContext;

#[test]
fn menu_read_accepts_its_own_press_and_release_but_no_later_change() {
    let install=crate::client::tests::install().expect("built engine required");
    let cx=TestAppContext::single();let _quit=ely_ui::testing::quit_on_drop(&cx);
    let (view,_)=cx.update(|app|live_view(app,&install));
    cx.update(|app|view.update(app,|v,_| {
        for early in [true,false] {
            let base=v.doc.clone();let mut down=base.clone();down.rev+=1;
            let mut up=down.clone();up.rev+=1;
            v.pointer_input.press(20);
            if !early {v.pointer_input.landed(20,Some(down.rev),&base);v.doc=down.clone();}
            let read=v.request_read();
            v.pointer_input.landed(20,Some(down.rev),&base);
            v.pointer_input.release(21);v.pointer_input.landed(21,Some(up.rev),&base);v.doc=up.clone();
            assert_eq!(v.checked_request_read(&read).unwrap(),up);
            v.doc.rev+=1;
            assert!(v.checked_request_read(&read).is_err(),"later cursor or command is refused");
            v.doc=up.clone();v.part+=1;
            assert!(v.checked_request_read(&read).is_err(),"another page context is refused");v.part-=1;
            v.pointer_input.press(22);
            assert!(v.checked_request_read(&read).is_err(),"another click is refused");
            v.doc=base;
        }
    }));
}

#[test]
fn menu_read_requires_a_matching_complete_pair_and_adjacent_revisions() {
    let install=crate::client::tests::install().expect("built engine required");
    let cx=TestAppContext::single();let _quit=ely_ui::testing::quit_on_drop(&cx);
    let (view,_)=cx.update(|app|live_view(app,&install));
    cx.update(|app|view.update(app,|v,_| {
        let base=v.doc.clone();let mut down=base.clone();down.rev+=1;
        let mut up=down.clone();up.rev+=2;
        v.pointer_input.press(30);let read=v.request_read();
        v.pointer_input.landed(30,Some(down.rev),&base);v.doc=down;
        assert!(v.checked_request_read(&read).is_err(),"press alone is insufficient");
        v.pointer_input.release(31);v.pointer_input.landed(31,Some(up.rev),&base);v.doc=up;
        assert!(v.checked_request_read(&read).is_err(),"an intervening revision is refused");
        v.pointer_input.clear();
        assert!(v.checked_request_read(&read).is_err(),"lost context is refused");
    }));
}

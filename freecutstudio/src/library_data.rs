//! The shape library: filled icons from Phosphor Icons (MIT, see assets/shapes/LICENSE).
//! Generated list; the SVGs are compiled into the app.

pub struct LibShape {
    pub name: &'static str,
    pub category: &'static str,
    pub svg: &'static [u8],
}

pub const SHAPES: &[LibShape] = &[
    LibShape {
        name: "Circle",
        category: "Basic",
        svg: include_bytes!("../assets/shapes/circle.svg"),
    },
    LibShape {
        name: "Square",
        category: "Basic",
        svg: include_bytes!("../assets/shapes/square.svg"),
    },
    LibShape {
        name: "Triangle",
        category: "Basic",
        svg: include_bytes!("../assets/shapes/triangle.svg"),
    },
    LibShape {
        name: "Diamond",
        category: "Basic",
        svg: include_bytes!("../assets/shapes/diamond.svg"),
    },
    LibShape {
        name: "Pentagon",
        category: "Basic",
        svg: include_bytes!("../assets/shapes/pentagon.svg"),
    },
    LibShape {
        name: "Hexagon",
        category: "Basic",
        svg: include_bytes!("../assets/shapes/hexagon.svg"),
    },
    LibShape {
        name: "Octagon",
        category: "Basic",
        svg: include_bytes!("../assets/shapes/octagon.svg"),
    },
    LibShape {
        name: "Star",
        category: "Basic",
        svg: include_bytes!("../assets/shapes/star.svg"),
    },
    LibShape {
        name: "Star four",
        category: "Basic",
        svg: include_bytes!("../assets/shapes/star-four.svg"),
    },
    LibShape {
        name: "Pentagram",
        category: "Basic",
        svg: include_bytes!("../assets/shapes/pentagram.svg"),
    },
    LibShape {
        name: "Heart",
        category: "Basic",
        svg: include_bytes!("../assets/shapes/heart.svg"),
    },
    LibShape {
        name: "Heart straight",
        category: "Basic",
        svg: include_bytes!("../assets/shapes/heart-straight.svg"),
    },
    LibShape {
        name: "Shield",
        category: "Basic",
        svg: include_bytes!("../assets/shapes/shield.svg"),
    },
    LibShape {
        name: "Seal",
        category: "Basic",
        svg: include_bytes!("../assets/shapes/seal.svg"),
    },
    LibShape {
        name: "Drop",
        category: "Basic",
        svg: include_bytes!("../assets/shapes/drop.svg"),
    },
    LibShape {
        name: "Heart half",
        category: "Love & party",
        svg: include_bytes!("../assets/shapes/heart-half.svg"),
    },
    LibShape {
        name: "Heart break",
        category: "Love & party",
        svg: include_bytes!("../assets/shapes/heart-break.svg"),
    },
    LibShape {
        name: "Gift",
        category: "Love & party",
        svg: include_bytes!("../assets/shapes/gift.svg"),
    },
    LibShape {
        name: "Balloon",
        category: "Love & party",
        svg: include_bytes!("../assets/shapes/balloon.svg"),
    },
    LibShape {
        name: "Cake",
        category: "Love & party",
        svg: include_bytes!("../assets/shapes/cake.svg"),
    },
    LibShape {
        name: "Crown",
        category: "Love & party",
        svg: include_bytes!("../assets/shapes/crown.svg"),
    },
    LibShape {
        name: "Crown simple",
        category: "Love & party",
        svg: include_bytes!("../assets/shapes/crown-simple.svg"),
    },
    LibShape {
        name: "Leaf",
        category: "Nature",
        svg: include_bytes!("../assets/shapes/leaf.svg"),
    },
    LibShape {
        name: "Tree",
        category: "Nature",
        svg: include_bytes!("../assets/shapes/tree.svg"),
    },
    LibShape {
        name: "Tree evergreen",
        category: "Nature",
        svg: include_bytes!("../assets/shapes/tree-evergreen.svg"),
    },
    LibShape {
        name: "Tree palm",
        category: "Nature",
        svg: include_bytes!("../assets/shapes/tree-palm.svg"),
    },
    LibShape {
        name: "Flower",
        category: "Nature",
        svg: include_bytes!("../assets/shapes/flower.svg"),
    },
    LibShape {
        name: "Flower tulip",
        category: "Nature",
        svg: include_bytes!("../assets/shapes/flower-tulip.svg"),
    },
    LibShape {
        name: "Flower lotus",
        category: "Nature",
        svg: include_bytes!("../assets/shapes/flower-lotus.svg"),
    },
    LibShape {
        name: "Plant",
        category: "Nature",
        svg: include_bytes!("../assets/shapes/plant.svg"),
    },
    LibShape {
        name: "Potted plant",
        category: "Nature",
        svg: include_bytes!("../assets/shapes/potted-plant.svg"),
    },
    LibShape {
        name: "Cactus",
        category: "Nature",
        svg: include_bytes!("../assets/shapes/cactus.svg"),
    },
    LibShape {
        name: "Clover",
        category: "Nature",
        svg: include_bytes!("../assets/shapes/clover.svg"),
    },
    LibShape {
        name: "Acorn",
        category: "Nature",
        svg: include_bytes!("../assets/shapes/acorn.svg"),
    },
    LibShape {
        name: "Mountains",
        category: "Nature",
        svg: include_bytes!("../assets/shapes/mountains.svg"),
    },
    LibShape {
        name: "Feather",
        category: "Nature",
        svg: include_bytes!("../assets/shapes/feather.svg"),
    },
    LibShape {
        name: "Sun",
        category: "Sky & weather",
        svg: include_bytes!("../assets/shapes/sun.svg"),
    },
    LibShape {
        name: "Moon",
        category: "Sky & weather",
        svg: include_bytes!("../assets/shapes/moon.svg"),
    },
    LibShape {
        name: "Cloud",
        category: "Sky & weather",
        svg: include_bytes!("../assets/shapes/cloud.svg"),
    },
    LibShape {
        name: "Cloud sun",
        category: "Sky & weather",
        svg: include_bytes!("../assets/shapes/cloud-sun.svg"),
    },
    LibShape {
        name: "Rainbow",
        category: "Sky & weather",
        svg: include_bytes!("../assets/shapes/rainbow.svg"),
    },
    LibShape {
        name: "Snowflake",
        category: "Sky & weather",
        svg: include_bytes!("../assets/shapes/snowflake.svg"),
    },
    LibShape {
        name: "Lightning",
        category: "Sky & weather",
        svg: include_bytes!("../assets/shapes/lightning.svg"),
    },
    LibShape {
        name: "Cat",
        category: "Animals",
        svg: include_bytes!("../assets/shapes/cat.svg"),
    },
    LibShape {
        name: "Dog",
        category: "Animals",
        svg: include_bytes!("../assets/shapes/dog.svg"),
    },
    LibShape {
        name: "Bird",
        category: "Animals",
        svg: include_bytes!("../assets/shapes/bird.svg"),
    },
    LibShape {
        name: "Fish",
        category: "Animals",
        svg: include_bytes!("../assets/shapes/fish.svg"),
    },
    LibShape {
        name: "Butterfly",
        category: "Animals",
        svg: include_bytes!("../assets/shapes/butterfly.svg"),
    },
    LibShape {
        name: "Horse",
        category: "Animals",
        svg: include_bytes!("../assets/shapes/horse.svg"),
    },
    LibShape {
        name: "Rabbit",
        category: "Animals",
        svg: include_bytes!("../assets/shapes/rabbit.svg"),
    },
    LibShape {
        name: "Cow",
        category: "Animals",
        svg: include_bytes!("../assets/shapes/cow.svg"),
    },
    LibShape {
        name: "Paw print",
        category: "Animals",
        svg: include_bytes!("../assets/shapes/paw-print.svg"),
    },
    LibShape {
        name: "Cherries",
        category: "Food",
        svg: include_bytes!("../assets/shapes/cherries.svg"),
    },
    LibShape {
        name: "Orange slice",
        category: "Food",
        svg: include_bytes!("../assets/shapes/orange-slice.svg"),
    },
    LibShape {
        name: "Carrot",
        category: "Food",
        svg: include_bytes!("../assets/shapes/carrot.svg"),
    },
    LibShape {
        name: "Pepper",
        category: "Food",
        svg: include_bytes!("../assets/shapes/pepper.svg"),
    },
    LibShape {
        name: "Avocado",
        category: "Food",
        svg: include_bytes!("../assets/shapes/avocado.svg"),
    },
    LibShape {
        name: "Cookie",
        category: "Food",
        svg: include_bytes!("../assets/shapes/cookie.svg"),
    },
    LibShape {
        name: "Coffee",
        category: "Food",
        svg: include_bytes!("../assets/shapes/coffee.svg"),
    },
    LibShape {
        name: "Ghost",
        category: "Holidays",
        svg: include_bytes!("../assets/shapes/ghost.svg"),
    },
    LibShape {
        name: "Skull",
        category: "Holidays",
        svg: include_bytes!("../assets/shapes/skull.svg"),
    },
    LibShape {
        name: "Bell",
        category: "Holidays",
        svg: include_bytes!("../assets/shapes/bell.svg"),
    },
    LibShape {
        name: "Egg",
        category: "Holidays",
        svg: include_bytes!("../assets/shapes/egg.svg"),
    },
    LibShape {
        name: "Star and crescent",
        category: "Holidays",
        svg: include_bytes!("../assets/shapes/star-and-crescent.svg"),
    },
    LibShape {
        name: "Star of david",
        category: "Holidays",
        svg: include_bytes!("../assets/shapes/star-of-david.svg"),
    },
    LibShape {
        name: "House",
        category: "Home & travel",
        svg: include_bytes!("../assets/shapes/house.svg"),
    },
    LibShape {
        name: "House simple",
        category: "Home & travel",
        svg: include_bytes!("../assets/shapes/house-simple.svg"),
    },
    LibShape {
        name: "Castle turret",
        category: "Home & travel",
        svg: include_bytes!("../assets/shapes/castle-turret.svg"),
    },
    LibShape {
        name: "Church",
        category: "Home & travel",
        svg: include_bytes!("../assets/shapes/church.svg"),
    },
    LibShape {
        name: "Anchor",
        category: "Home & travel",
        svg: include_bytes!("../assets/shapes/anchor.svg"),
    },
    LibShape {
        name: "Sailboat",
        category: "Home & travel",
        svg: include_bytes!("../assets/shapes/sailboat.svg"),
    },
    LibShape {
        name: "Airplane",
        category: "Home & travel",
        svg: include_bytes!("../assets/shapes/airplane.svg"),
    },
    LibShape {
        name: "Rocket",
        category: "Home & travel",
        svg: include_bytes!("../assets/shapes/rocket.svg"),
    },
    LibShape {
        name: "Car",
        category: "Home & travel",
        svg: include_bytes!("../assets/shapes/car.svg"),
    },
    LibShape {
        name: "Bicycle",
        category: "Home & travel",
        svg: include_bytes!("../assets/shapes/bicycle.svg"),
    },
    LibShape {
        name: "Umbrella",
        category: "Home & travel",
        svg: include_bytes!("../assets/shapes/umbrella.svg"),
    },
    LibShape {
        name: "Music note",
        category: "Hobbies",
        svg: include_bytes!("../assets/shapes/music-note.svg"),
    },
    LibShape {
        name: "Music notes",
        category: "Hobbies",
        svg: include_bytes!("../assets/shapes/music-notes.svg"),
    },
    LibShape {
        name: "Guitar",
        category: "Hobbies",
        svg: include_bytes!("../assets/shapes/guitar.svg"),
    },
    LibShape {
        name: "Palette",
        category: "Hobbies",
        svg: include_bytes!("../assets/shapes/palette.svg"),
    },
    LibShape {
        name: "Scissors",
        category: "Hobbies",
        svg: include_bytes!("../assets/shapes/scissors.svg"),
    },
    LibShape {
        name: "Pencil",
        category: "Hobbies",
        svg: include_bytes!("../assets/shapes/pencil.svg"),
    },
    LibShape {
        name: "Book",
        category: "Hobbies",
        svg: include_bytes!("../assets/shapes/book.svg"),
    },
    LibShape {
        name: "Camera",
        category: "Hobbies",
        svg: include_bytes!("../assets/shapes/camera.svg"),
    },
    LibShape {
        name: "Key",
        category: "Hobbies",
        svg: include_bytes!("../assets/shapes/key.svg"),
    },
    LibShape {
        name: "Puzzle piece",
        category: "Hobbies",
        svg: include_bytes!("../assets/shapes/puzzle-piece.svg"),
    },
    LibShape {
        name: "Lightbulb",
        category: "Hobbies",
        svg: include_bytes!("../assets/shapes/lightbulb.svg"),
    },
    LibShape {
        name: "Smiley",
        category: "Fun",
        svg: include_bytes!("../assets/shapes/smiley.svg"),
    },
    LibShape {
        name: "Smiley wink",
        category: "Fun",
        svg: include_bytes!("../assets/shapes/smiley-wink.svg"),
    },
    LibShape {
        name: "Alien",
        category: "Fun",
        svg: include_bytes!("../assets/shapes/alien.svg"),
    },
    LibShape {
        name: "Planet",
        category: "Fun",
        svg: include_bytes!("../assets/shapes/planet.svg"),
    },
    LibShape {
        name: "Soccer ball",
        category: "Sports",
        svg: include_bytes!("../assets/shapes/soccer-ball.svg"),
    },
    LibShape {
        name: "Baseball",
        category: "Sports",
        svg: include_bytes!("../assets/shapes/baseball.svg"),
    },
    LibShape {
        name: "Trophy",
        category: "Sports",
        svg: include_bytes!("../assets/shapes/trophy.svg"),
    },
    LibShape {
        name: "Medal",
        category: "Sports",
        svg: include_bytes!("../assets/shapes/medal.svg"),
    },
    LibShape {
        name: "Peace",
        category: "Signs",
        svg: include_bytes!("../assets/shapes/peace.svg"),
    },
    LibShape {
        name: "Yin yang",
        category: "Signs",
        svg: include_bytes!("../assets/shapes/yin-yang.svg"),
    },
    LibShape {
        name: "Infinity",
        category: "Signs",
        svg: include_bytes!("../assets/shapes/infinity.svg"),
    },
    LibShape {
        name: "Spade",
        category: "Signs",
        svg: include_bytes!("../assets/shapes/spade.svg"),
    },
    LibShape {
        name: "Club",
        category: "Signs",
        svg: include_bytes!("../assets/shapes/club.svg"),
    },
];
